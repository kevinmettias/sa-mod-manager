//! Marker positions from the game's compiled scripts, in the order the scripts
//! create the items, which is also the order a new game's save lists them.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::archive_cipher::ArchiveCipher;
use crate::image_archive::ImageArchive;
use crate::script::{Operand, ScriptEvent, ScriptEvents};
use crate::{CodecError, FileSource};

use super::{cipher, effective_path};

const SCRIPT_ARCHIVE: &str = "common/data/cdimages/script.img";
const STUNT_JUMP_SCRIPT: &str = "stunt.sco";
const PIGEON_SCRIPT: &str = "initial.sco";
const POLICE_DATABASE_SCRIPT: &str = "main.sco";
/// The model of a flying rat: the hash of `cj_pigeon_1`.
pub(super) const PIGEON_MODEL: i32 = 0x9895_2AEB_u32.cast_signed();
/// The police database lists the most wanted as its records 1 to 30.
const MOST_WANTED_RECORDS: RangeInclusive<i32> = 1..=30;
/// The five corner and camera points and the reward of one stunt jump.
const STUNT_JUMP_ARGUMENTS: usize = 16;

/// The middle of each unique stunt jump's take-off zone, in jump order.
pub fn stunt_jump_positions<S: FileSource>(source: &S) -> Result<Vec<[f64; 2]>, CodecError>
{
    return stunt_jumps_with(source, &cipher(source)?);
}

/// The position of each pigeon (flying rat), in creation order.
pub fn pigeon_positions<S: FileSource>(source: &S) -> Result<Vec<[f64; 2]>, CodecError>
{
    return pigeons_with(source, &cipher(source)?);
}

/// The last known address of each most wanted criminal, in the order of the
/// police database, which is also the order of its records in a save.
pub fn most_wanted_positions<S: FileSource>(source: &S) -> Result<Vec<[f64; 2]>, CodecError>
{
    return most_wanted_with(source, &cipher(source)?);
}

/// The archive every position is read from, relative to the install root.
pub fn position_source<S: FileSource>(source: &S) -> Result<String, CodecError>
{
    return effective_path(source, SCRIPT_ARCHIVE)?
        .ok_or_else(|| CodecError::new(format!("`{SCRIPT_ARCHIVE}` is missing")));
}

pub(super) fn stunt_jumps_with<S: FileSource>(
    source: &S,
    cipher: &ArchiveCipher,
) -> Result<Vec<[f64; 2]>, CodecError>
{
    let events: Vec<ScriptEvent> =
        script_events(source, cipher, STUNT_JUMP_SCRIPT)?.collect::<Result<_, _>>()?;
    let missing = || CodecError::new(format!("`{STUNT_JUMP_SCRIPT}` registers no stunt jumps"));
    // The script fills one array of points per corner, then registers every
    // jump from the arrays in a loop.
    let (near, far) = events
        .iter()
        .find_map(|event| match event
        {
            ScriptEvent::NativeCall(arguments) if arguments.len() == STUNT_JUMP_ARGUMENTS =>
            {
                take_off_arrays(arguments)
            }
            _ => None,
        })
        .ok_or_else(missing)?;
    let near = stored_points(&events, near);
    let far = stored_points(&events, far);
    let mut positions = Vec::with_capacity(near.len());
    for (index, [near_x, near_y]) in &near
    {
        // The jumps must be numbered from zero without a gap, or the markers
        // would name the wrong jumps.
        let expected = i32::try_from(positions.len()).unwrap_or(i32::MAX);
        let Some([far_x, far_y]) = far.get(index).filter(|_| *index == expected) else
        {
            return Err(CodecError::new(format!(
                "`{STUNT_JUMP_SCRIPT}` has no take-off zone for jump {expected}"
            )));
        };
        positions.push([f64::midpoint(*near_x, *far_x), f64::midpoint(*near_y, *far_y)]);
    }
    if positions.is_empty()
    {
        return Err(missing());
    }
    return Ok(positions);
}

pub(super) fn pigeons_with<S: FileSource>(
    source: &S,
    cipher: &ArchiveCipher,
) -> Result<Vec<[f64; 2]>, CodecError>
{
    let mut positions = Vec::new();
    for event in script_events(source, cipher, PIGEON_SCRIPT)?
    {
        // Creating a pickup: model, type, a flag, then its position.
        if let ScriptEvent::NativeCall(arguments) = event?
            && let [Operand::Integer(PIGEON_MODEL), _, _, x, y, _, ..] = arguments.as_slice()
        {
            positions.push(point(*x, *y).ok_or_else(|| {
                return CodecError::new(format!(
                    "`{PIGEON_SCRIPT}` computes the position of pigeon {}",
                    positions.len()
                ));
            })?);
        }
    }
    if positions.is_empty()
    {
        return Err(CodecError::new(format!("`{PIGEON_SCRIPT}` creates no pigeons")));
    }
    return Ok(positions);
}

pub(super) fn most_wanted_with<S: FileSource>(
    source: &S,
    cipher: &ArchiveCipher,
) -> Result<Vec<[f64; 2]>, CodecError>
{
    let mut addresses = BTreeMap::new();
    for event in script_events(source, cipher, POLICE_DATABASE_SCRIPT)?
    {
        // Adding a database record: its number, surname, first name and address
        // text, then the address position.
        if let ScriptEvent::ScriptCall(arguments) = event?
            && let [
                Operand::Integer(record),
                Operand::Text,
                Operand::Text,
                Operand::Text,
                x,
                y,
                _,
                Operand::Text,
                ..,
            ] = arguments.as_slice()
            && MOST_WANTED_RECORDS.contains(record)
            && let Some(position) = point(*x, *y)
        {
            addresses.insert(*record, position);
        }
        // The records come early in the game's largest script.
        if addresses.len() == MOST_WANTED_RECORDS.count()
        {
            break;
        }
    }
    let mut positions = Vec::new();
    for record in MOST_WANTED_RECORDS
    {
        positions.push(addresses.get(&record).copied().ok_or_else(|| {
            return CodecError::new(format!(
                "`{POLICE_DATABASE_SCRIPT}` has no address for police record {record}"
            ));
        })?);
    }
    return Ok(positions);
}

fn script_events<'a, S: FileSource>(
    source: &S,
    cipher: &'a ArchiveCipher,
    name: &str,
) -> Result<impl Iterator<Item = Result<ScriptEvent, CodecError>> + use<'a, S>, CodecError>
{
    let path = position_source(source)?;
    let archive = ImageArchive::open(source, &path, || Ok(cipher))?;
    let bytes = archive.read_entry(source, &path, name)?;
    let context = format!("read `{name}` in `{path}`");
    let events = ScriptEvents::new(&bytes, cipher).map_err(|err| err.within(&context))?;
    return Ok(events.map(move |event| return event.map_err(|err| err.within(&context))));
}

/// The arrays the first two points of a stunt jump are read from.
fn take_off_arrays(arguments: &[Operand]) -> Option<(i32, i32)>
{
    let array_at = |first: usize| {
        return match arguments.get(first)
        {
            Some(Operand::Component { array, word: 0 }) => Some(*array),
            _ => None,
        };
    };
    return Some((array_at(0)?, array_at(3)?));
}

fn stored_points(events: &[ScriptEvent], wanted: i32) -> BTreeMap<i32, [f64; 2]>
{
    let mut points = BTreeMap::new();
    for event in events
    {
        if let ScriptEvent::ElementStore { array, index, words } = event
            && *array == wanted
            && let [x, y, _] = words.as_slice()
            && let Some(position) = point(*x, *y)
        {
            points.insert(*index, position);
        }
    }
    return points;
}

fn point(x: Operand, y: Operand) -> Option<[f64; 2]>
{
    return match (x, y)
    {
        (Operand::Float(x), Operand::Float(y)) => Some([f64::from(x), f64::from(y)]),
        _ => None,
    };
}
