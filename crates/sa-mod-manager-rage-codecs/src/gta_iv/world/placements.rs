//! What stands where (`.wpl`, version 3). A list in a folder has the simple versions of
//! large things, and the lists in the archives that belong to it have the things themselves:
//! each says by a number which one of the first list stands for it from afar. A simple
//! version can have a still simpler one the same way.

use super::lists::bytes_of;
use super::{Archived, PLACEMENTS};
use crate::{CodecError, FileSource, read_u32};

const VERSION: u32 = 3;
const HEADER_BYTES: usize = 68;
const THING_BYTES: usize = 48;
/// After the name of a list, in the names of those that belong to it: `_stream3`, `_strbig0`.
/// Others are only there in some mission.
const BELONGS: &str = "_str";

/// Something in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thing
{
    /// The hash of the model's name.
    pub(super) model: u32,
    pub(super) place: [f32; 3],
    pub(super) turn: [f32; 4],
    /// Which thing of the list in the folder stands for it from afar.
    simple: Option<usize>,
}

/// Everything in its place.
#[derive(Debug, Default)]
pub(super) struct Standing
{
    /// The things as they are seen from close by, and whether each has a simple version.
    pub(super) near: Vec<(Thing, bool)>,
    /// The simple versions of these.
    pub(super) simple: Vec<Thing>,
}

impl Standing
{
    pub(super) fn read<S: FileSource>(source: &S, paths: &[String], archived: &Archived) -> Result<Self, CodecError>
    {
        let mut standing = Self::default();
        for path in paths
        {
            let own = things(&bytes_of(source, path)?);
            let first = path.rsplit('/').next().and_then(|name| return name.rsplit_once('.')).map_or("", |(stem, _)| return stem);
            let first = format!("{}{BELONGS}", first.to_ascii_lowercase());
            let mut streamed: Vec<(&String, _)> = archived.files.iter().filter(|(name, _)| return name.starts_with(&first) && name.ends_with(PLACEMENTS)).collect();
            streamed.sort_by_key(|(name, _)| return *name);
            let mut others = Vec::new();
            for (_, place) in streamed
            {
                let length = usize::try_from(place.range.length).map_err(|_| return CodecError::new("a list is too large"))?;
                others.extend(things(&source.read_range(&place.archive, place.range.offset, length)?));
            }
            standing.add(own, others);
        }
        return Ok(standing);
    }

    fn add(&mut self, own: Vec<Thing>, others: Vec<Thing>)
    {
        let mut stands_for_others = vec![false; own.len()];
        for simple in own.iter().chain(&others).filter_map(|thing| return thing.simple)
        {
            if let Some(stands) = stands_for_others.get_mut(simple)
            {
                *stands = true;
            }
        }
        // What stands for something is not seen from close by itself.
        let near: Vec<Thing> = own.iter().zip(&stands_for_others).filter(|(_, stands)| return !**stands).map(|(thing, _)| return *thing).chain(others).collect();
        let mut is_needed = vec![false; own.len()];
        for thing in near
        {
            let simple = thing.simple.and_then(|simple| return is_needed.get_mut(simple));
            self.near.push((thing, simple.is_some()));
            if let Some(needed) = simple
            {
                *needed = true;
            }
        }
        self.simple.extend(own.into_iter().zip(is_needed).filter(|(_, needed)| return *needed).map(|(thing, _)| return thing));
    }
}

/// The things of one list; none when it is of another version.
fn things(bytes: &[u8]) -> Vec<Thing>
{
    let count = read_u32(bytes, 4).and_then(|count| return usize::try_from(count).ok()).filter(|_| return read_u32(bytes, 0) == Some(VERSION));
    let rows = bytes.get(HEADER_BYTES..).unwrap_or_default().chunks_exact(THING_BYTES);
    return rows.take(count.unwrap_or(0)).filter_map(thing).collect();
}

fn thing(row: &[u8]) -> Option<Thing>
{
    let number = |place: usize| return read_u32(row, place).map(f32::from_bits).filter(|number| return number.is_finite());
    // The number is negative for a thing that has no simple version.
    let simple = read_u32(row, 36)?;
    return Some(Thing {
        model: read_u32(row, 28)?,
        place: [number(0)?, number(4)?, number(8)?],
        // The game says how the world is turned as the thing sees it.
        turn: [-number(12)?, -number(16)?, -number(20)?, number(24)?],
        simple: i32::try_from(simple).ok().and_then(|simple| return usize::try_from(simple).ok()),
    });
}
