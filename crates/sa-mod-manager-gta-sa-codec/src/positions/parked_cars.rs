//! Where the game parks a vehicle of a certain model and puts a new one when it
//! is gone: its car generators. The mission script makes some and switches them
//! on and off; others stand in the placement files, most of them in the archive.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Vehicle jobs".

use super::level::placement_rows;
use super::script::{
    Argument, CREATE_CAR_GENERATOR, CREATE_CAR_GENERATOR_WITH_PLATE, Call, Command, SWITCH_CAR_GENERATOR, Script,
};
use super::ReadFile;
use crate::archive::{ReadArchive, entries};
use crate::{CodecError, read_f32, read_i32, read_u32};

/// The arguments of the script's command.
const MODEL: usize = 4;
const LOCKED_CHANCE: usize = 9;
/// A generator that is switched to more cars than this never runs out.
const MOST_COUNTED_CARS: i32 = 100;

/// The files of the archive that the game loads around the player. The few others
/// come and go with the story.
const STREAMED: &str = "_stream";
const PLACEMENTS: &str = ".ipl";
const HEADER_BYTES: usize = 76;
const COUNT_OFFSET: usize = 20;
const GENERATORS_OFFSET: usize = 60;
const GENERATOR_BYTES: usize = 48;

/// The flag of a generator that works however many cars are parked around.
const IGNORES_LIMIT: i32 = 2;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParkedCar
{
    pub(super) model: i32,
    pub(super) point: [f64; 3],
    /// The game leaves it out when enough other cars are parked around the player.
    pub(super) can_be_left_out: bool,
    /// How often its doors are locked, in percent.
    pub(super) locked_chance: i32,
}

/// The commands that [`scripted`] looks at.
pub(super) const COMMANDS: [&Command; 3] =
    [&CREATE_CAR_GENERATOR, &CREATE_CAR_GENERATOR_WITH_PLATE, &SWITCH_CAR_GENERATOR];

/// The parked cars of the script that are there from the start of the game to its
/// end: those the script only ever switches on. `calls` has every call of
/// [`COMMANDS`].
pub(super) fn scripted(script: &Script, calls: &[Call]) -> Vec<ParkedCar>
{
    let switches: Vec<&Call> = calls.iter().filter(|call| return call.is(&SWITCH_CAR_GENERATOR)).collect();
    let stays = |handle: u16| {
        let mut amounts = switches.iter().filter_map(|switch| return amount_for(switch, handle)).peekable();
        return amounts.peek().is_some() && amounts.all(|amount| return amount > MOST_COUNTED_CARS);
    };
    return calls
        .iter()
        .filter(|call| return call.is(&CREATE_CAR_GENERATOR) || call.is(&CREATE_CAR_GENERATOR_WITH_PLATE))
        .filter_map(|call| {
            let Some(Argument::Global(handle)) = call.arguments.last() else
            {
                return None;
            };
            let integer = |index: usize| {
                return match call.arguments.get(index)?
                {
                    Argument::Integer(value) => Some(*value),
                    _ => None,
                };
            };
            let car = ParkedCar {
                model: integer(MODEL)?,
                point: script.point(call, 0)?,
                can_be_left_out: false,
                locked_chance: integer(LOCKED_CHANCE)?,
            };
            return stays(*handle).then_some(car);
        })
        .collect();
}

/// What a switch sets the generator behind a global to; `None` when it is about
/// another one.
fn amount_for(switch: &Call, handle: u16) -> Option<i32>
{
    let [generator, Argument::Integer(amount)] = switch.arguments.as_slice() else
    {
        return None;
    };
    let is_meant = match generator
    {
        Argument::Global(global) => *global == handle,
        Argument::GlobalArray { first, size } =>
        {
            handle.checked_sub(*first).is_some_and(|element| return element < u16::from(*size))
        }
        _ => false,
    };
    return is_meant.then_some(*amount);
}

/// The parked cars of the placement files. They work whenever the game has their
/// part of the map loaded.
pub(super) fn placed(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<Vec<ParkedCar>, CodecError>
{
    let rows = placement_rows(read, "cars")?;
    let records = archived_records(read_archive)?;
    let archived = records.as_chunks::<GENERATOR_BYTES>().0.iter().filter_map(|record| return from_record(record));
    return Ok(rows.iter().filter_map(|row| return from_row(row)).chain(archived).collect());
}

/// The generators of all placement files in the archive, one after the other as
/// the files hold them. Only these parts of the archive are read.
pub(super) fn archived_records(read: ReadArchive<'_>) -> Result<Vec<u8>, CodecError>
{
    let files = entries(read, |name| {
        let name = name.to_ascii_lowercase();
        return name.contains(STREAMED) && name.ends_with(PLACEMENTS);
    })?;
    let mut records = Vec::new();
    for file in files
    {
        let part = |offset: usize, length: usize| {
            let end = offset.checked_add(length).filter(|end| return *end <= file.length)?;
            let start = end.checked_sub(length)?;
            return read(file.offset.checked_add(u64::try_from(start).ok()?)?, length);
        };
        // A file in the text format has no parked cars that the game would read.
        let Some(header) = part(0, HEADER_BYTES).filter(|header| return header.starts_with(b"bnry")) else
        {
            continue;
        };
        let section = generators_section(&header).and_then(|(offset, length)| return part(offset, length));
        records.extend(section.ok_or_else(|| {
            return CodecError::new(format!("the parked cars of `{}` in the archive are cut short", file.name));
        })?);
    }
    return Ok(records);
}

/// Where a binary placement file keeps its generators, and how many bytes.
fn generators_section(header: &[u8]) -> Option<(usize, usize)>
{
    let number = |offset: usize| return usize::try_from(read_u32(header, offset)?).ok();
    return Some((number(GENERATORS_OFFSET)?, number(COUNT_OFFSET)?.checked_mul(GENERATOR_BYTES)?));
}

/// Place and heading, model, two colours, flags, the chances of an alarm and of
/// locked doors, two delays: four bytes each.
fn from_record(record: &[u8]) -> Option<ParkedCar>
{
    return Some(ParkedCar {
        model: read_i32(record, 16)?,
        point: [read_f32(record, 0)?, read_f32(record, 4)?, read_f32(record, 8)?],
        can_be_left_out: read_i32(record, 28)? & IGNORES_LIMIT == 0,
        locked_chance: read_i32(record, 36)?,
    });
}

/// The same as a row of a text file.
fn from_row(row: &[String]) -> Option<ParkedCar>
{
    let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
    let integer = |column: usize| return row.get(column)?.parse::<i32>().ok();
    return Some(ParkedCar {
        model: integer(4)?,
        point: [number(0)?, number(1)?, number(2)?],
        can_be_left_out: integer(7)? & IGNORES_LIMIT == 0,
        locked_chance: integer(9)?,
    });
}
