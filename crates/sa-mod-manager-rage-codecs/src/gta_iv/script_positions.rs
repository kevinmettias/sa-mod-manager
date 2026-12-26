//! Marker positions the game's scripts list in full, in the order the scripts
//! create the items, which is also the order a new game's save lists them.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::script::{Action, Operand, Place, Root};
use crate::{CodecError, FileSource};

use super::item_places::ItemPlaces;
use super::script_places::{Point, constant_point, element_points};
use super::scripts::Scripts;

const STUNT_JUMP_SCRIPT: &str = "stunt.sco";
const PICKUP_SCRIPT: &str = "initial.sco";
const POLICE_DATABASE_SCRIPT: &str = "main.sco";
/// The model of a flying rat: the hash of `cj_pigeon_1`.
pub(super) const PIGEON_MODEL: i32 = 0x9895_2AEB_u32.cast_signed();
/// The model of a seagull. The episodes have those in place of the pigeons.
pub(super) const SEAGULL_MODEL: i32 = -1_670_051_398;
/// The police database lists the most wanted as its records 1 to 30.
const MOST_WANTED_RECORDS: RangeInclusive<i32> = 1..=30;
/// The five corner and camera points and the reward of one stunt jump.
const STUNT_JUMP_ARGUMENTS: usize = 16;

/// The middle of each unique stunt jump's take-off zone, in jump order.
pub fn stunt_jumps<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let script = scripts.script(STUNT_JUMP_SCRIPT)?;
    let missing = || CodecError::new(format!("`{STUNT_JUMP_SCRIPT}` registers no stunt jumps"));
    // The script fills one array of points per corner, then registers every
    // jump from the arrays in a loop.
    let (near, far) = script
        .events
        .iter()
        .find_map(|event| match &event.action
        {
            Action::Native { arguments, .. } if arguments.len() == STUNT_JUMP_ARGUMENTS =>
            {
                take_off_arrays(arguments)
            }
            _ => None,
        })
        .ok_or_else(missing)?;
    let near = element_points(&script, near);
    let far = element_points(&script, far);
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
    return Ok(ItemPlaces::Listed(positions));
}

/// The arrays the first two points of a stunt jump are read from.
fn take_off_arrays(arguments: &[Operand]) -> Option<(Root, Root)>
{
    let array_at = |first: usize| {
        return match arguments.get(first)
        {
            Some(Operand::Word(Place { root, word: 0, .. })) => Some(*root),
            _ => None,
        };
    };
    return Some((array_at(0)?, array_at(3)?));
}

/// The position of each pigeon (flying rat), in creation order.
pub fn pigeons<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    return birds(scripts, PIGEON_MODEL, "pigeon");
}

/// The position of each seagull of an episode, in creation order.
pub fn seagulls<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    return birds(scripts, SEAGULL_MODEL, "seagull");
}

fn birds<S: FileSource>(
    scripts: &Scripts<'_, S>,
    wanted: i32,
    bird: &str,
) -> Result<ItemPlaces, CodecError>
{
    let mut positions: Vec<Point> = Vec::new();
    for event in scripts.events(PICKUP_SCRIPT)?
    {
        // Creating a pickup: model, type, a flag, then its position.
        if let Action::Native { arguments, .. } = event?.action
            && let [Operand::Integer(model), _, _, position @ ..] = arguments.as_slice()
            && *model == wanted
            && position.len() >= 3
        {
            positions.push(constant_point(position).ok_or_else(|| {
                return CodecError::new(format!(
                    "`{PICKUP_SCRIPT}` computes the position of {bird} {}",
                    positions.len()
                ));
            })?);
        }
    }
    if positions.is_empty()
    {
        return Err(CodecError::new(format!("`{PICKUP_SCRIPT}` creates no {bird}s")));
    }
    return Ok(ItemPlaces::Listed(positions));
}

/// The last known address of each most wanted criminal, in the order of the
/// police database, which is also the order of its records in a save.
pub fn most_wanted<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let mut addresses = BTreeMap::new();
    for event in scripts.events(POLICE_DATABASE_SCRIPT)?
    {
        // Adding a database record: its number, surname, first name and address
        // text, then the address position.
        if let Action::Call { arguments, .. } = event?.action
            && let [
                Operand::Integer(record),
                Operand::Text(_),
                Operand::Text(_),
                Operand::Text(_),
                position @ ..,
            ] = arguments.as_slice()
            && MOST_WANTED_RECORDS.contains(record)
            && let Some(position) = constant_point(position)
        {
            addresses.insert(*record, position);
        }
        // The records come early in the game's largest script.
        if addresses.len() == MOST_WANTED_RECORDS.count()
        {
            break;
        }
    }
    let positions: Result<Vec<Point>, CodecError> = MOST_WANTED_RECORDS
        .map(|record| {
            return addresses.get(&record).copied().ok_or_else(|| {
                return CodecError::new(format!(
                    "`{POLICE_DATABASE_SCRIPT}` has no address for police record {record}"
                ));
            });
        })
        .collect();
    return positions.map(ItemPlaces::Listed);
}
