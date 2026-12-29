//! A square of the city (`.czn_pc`): what stands where in it, its ground, and all of it as one
//! simplified model.

use super::frame::{Materials, Numbers, part_heads};
use super::mesh::Part;
use crate::prelude::*;

/// The sections of the file that are read here.
const THINGS: u32 = 0x2233;
const GROUND: u32 = 0x2237;
const JOINED: u32 = 0x2252;
const SECTION_HEAD: usize = 0x20;

const THING_BYTES: usize = 176;
const NAME_ROW: usize = 16;

/// The names of the models a zone uses, and a row for each thing with where its name begins.
const NAMES: usize = 0x20;
const HEAD_MARK: &[u8] = b"SR3Z";
const HEAD_ROWS: usize = 0x58;
const ROW_BYTES: usize = 14;
const ROW_NAME: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thing
{
    pub(super) place: [f32; 3],
    pub(super) turn: [f32; 4],
}

/// A part of the ground: where it lies, the materials of all parts, and the part itself with
/// which of these it uses.
pub(super) type GroundPart<'a> = (Thing, std::rc::Rc<Materials>, (Part<'a>, Vec<u32>));

pub(in crate::saints_row_3) struct Zone(Vec<u8>);

impl Zone
{
    pub(in crate::saints_row_3) fn new(bytes: Vec<u8>) -> Self
    {
        return Self(bytes);
    }

    pub(super) fn bytes(&self) -> &[u8]
    {
        return &self.0;
    }

    /// Where the contents of the first section with this number begin and end.
    fn section(&self, wanted: u32) -> Option<(usize, usize)>
    {
        let mut at = 0_usize;
        loop
        {
            let number = read_u32(&self.0, at)?;
            let start = at.checked_add(SECTION_HEAD)?;
            let end = start.checked_add(usize::try_from(read_u32(&self.0, at.checked_add(4)?)?).ok()?)?;
            if end > self.0.len()
            {
                return None;
            }
            if number == wanted
            {
                return Some((start, end));
            }
            at = end;
        }
    }

    /// The contents of a section that is read somewhere else.
    pub(in crate::saints_row_3) fn contents(&self, wanted: u32) -> Option<&[u8]>
    {
        let (start, end) = self.section(wanted)?;
        return self.0.get(start..end);
    }

    fn thing(&self, at: usize) -> Option<Thing>
    {
        let numbers = Numbers(&self.0);
        return Some(Thing { place: numbers.floats(at.checked_add(0x18)?)?, turn: numbers.floats(at.checked_add(0x24)?)? });
    }

    /// The things of the square with the names of their models. `head` is the other file of
    /// the zone, with these names.
    pub(super) fn things(&self, head: &[u8]) -> Result<Vec<(String, Thing)>, String>
    {
        let Some((start, _)) = self.section(THINGS) else
        {
            return Ok(Vec::new());
        };
        let read = || {
            let numbers = Numbers(&self.0);
            let count = numbers.count(start)?;
            let first = numbers.after_names(start.checked_add(0x10)?, start.checked_add(8)?)?.checked_add(count.checked_mul(NAME_ROW)?)?;
            let length = usize::try_from(read_u32(head, 4)?).ok()?;
            let names = head.get(NAMES..NAMES.checked_add(length)?)?;
            let behind = head.get(NAMES.checked_add(length)?..)?;
            let mark = behind.windows(HEAD_MARK.len()).position(|bytes| return bytes == HEAD_MARK);
            let rows = mark.map(|mark| return behind.get(mark.saturating_add(HEAD_ROWS)..).unwrap_or_default()).unwrap_or_default();
            if count == 0
            {
                return Some(Vec::new());
            }
            let things = rows.chunks_exact(ROW_BYTES).take(count).enumerate().map(|(number, row)| {
                let name = names.get(usize::from(read_u16(row, ROW_NAME)?)..)?;
                let end = name.iter().position(|byte| return *byte == 0)?;
                let name = String::from_utf8_lossy(name.get(..end)?).to_ascii_lowercase();
                return Some((name, self.thing(first.checked_add(number.checked_mul(THING_BYTES)?)?)?));
            });
            return things.collect::<Option<Vec<_>>>().filter(|things| return things.len() == count);
        };
        return read().ok_or_else(|| return "its things are not in the form that is known".to_string());
    }

    /// The ground of the square; nothing for a square of water.
    pub(super) fn ground(&self) -> Result<Vec<GroundPart<'_>>, String>
    {
        let Some((start, end)) = self.section(GROUND) else
        {
            return Ok(Vec::new());
        };
        let read = || {
            let numbers = Numbers(&self.0);
            let (count, materials) = (numbers.count(start)?, numbers.count(start.checked_add(8)?)?);
            if count == 0
            {
                return Some(Vec::new());
            }
            let names = numbers.after_names(start.checked_add(0x18)?, start.checked_add(0x10)?)?.checked_add(count.checked_mul(NAME_ROW)?)?;
            let (materials, behind) = Materials::read(&self.0, materials, names, names.checked_add(4)?)?;
            let materials = std::rc::Rc::new(materials);
            let mut at = behind.checked_add(count.checked_mul(8)?)?.checked_next_multiple_of(16)?;
            let mut lists = Vec::new();
            for _ in 0..count
            {
                let (list, end) = numbers.list(at)?;
                lists.push(list);
                at = end;
            }
            let heads = part_heads(&self.0, at.checked_add(count.checked_mul(THING_BYTES)?)?, end);
            let things = heads.into_iter().zip(lists).enumerate().map(|(number, (part, list))| {
                return Some((self.thing(at.checked_add(number.checked_mul(THING_BYTES)?)?)?, std::rc::Rc::clone(&materials), (part, list)));
            });
            return things.collect::<Option<Vec<_>>>().filter(|parts| return parts.len() == count);
        };
        return read().ok_or_else(|| return "its ground is not in the form that is known".to_string());
    }

    /// The buildings of the square as one simplified model, with the place it is counted from.
    pub(super) fn joined(&self) -> Result<Option<([f32; 3], Materials, Vec<(Part<'_>, Vec<u32>)>)>, String>
    {
        let Some((start, end)) = self.section(JOINED) else
        {
            return Ok(None);
        };
        let read = || {
            let numbers = Numbers(&self.0);
            let place = numbers.floats(start.checked_add(8)?)?;
            // Two bytes and one byte for each material stand before them.
            let count = numbers.count(start.checked_add(0x50)?)?;
            let rows = [2_usize, 1].map(|bytes| return count.saturating_mul(bytes).next_multiple_of(16));
            let at = start.checked_add(0x80)?.checked_add(rows[0])?.checked_add(rows[1])?;
            let (materials, behind) = Materials::at(&self.0, at)?;
            let parts = part_heads(&self.0, behind, end).into_iter().map(|part| {
                let list = numbers.list_before(part.at, count).unwrap_or_default();
                return (part, list);
            });
            return Some((place, materials, parts.collect()));
        };
        return read().map(Some).ok_or_else(|| return "its simplified model is not in the form that is known".to_string());
    }
}
