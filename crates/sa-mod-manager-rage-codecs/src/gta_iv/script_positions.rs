//! Marker positions the game's scripts list in full, in the order the scripts
//! create the items, which is also the order a new game's save lists them.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::script::{Action, Element, Operand, Place, Root};
use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, Span};
use super::script_places::{Point, constant_height, constant_point, element_points, stored_point};
use super::scripts::Scripts;

const STUNT_JUMP_SCRIPT: &str = "stunt.sco";
pub(super) const PICKUP_SCRIPT: &str = "initial.sco";
/// Creates a pickup: model, how it comes back, the rounds, its position and turn,
/// then where to keep it.
pub(super) const CREATE_PICKUP: u32 = 0x675E_5940;
const POLICE_DATABASE_SCRIPT: &str = "main.sco";
const BRIDGE_SCRIPT: &str = "stat_bridge.sco";
const HELICOPTER_TOUR_SCRIPT: &str = "manhat_heli_tours.sco";
const HELICOPTER_TOURS: usize = 5;
/// Whether somebody is in a box: who, then its middle and its size.
const IS_IN_BOX: u32 = 0x0437_222B;
/// Whether somebody is in a slanted box: who, then the two ends of its middle line.
const IS_IN_SLANTED_BOX: u32 = 0x6101_57C9;
/// The model of a flying rat: the hash of `cj_pigeon_1`.
pub(super) const PIGEON_MODEL: i32 = 0x9895_2AEB_u32.cast_signed();
/// The model of a seagull. The episodes have those in place of the pigeons.
pub(super) const SEAGULL_MODEL: i32 = -1_670_051_398;
/// The police database lists the most wanted as its records 1 to 30.
const MOST_WANTED_RECORDS: RangeInclusive<i32> = 1..=30;
/// The five corner and camera points and the reward of one stunt jump.
const STUNT_JUMP_ARGUMENTS: usize = 16;

/// The middle of each unique stunt jump's take-off zone and of the zone in which
/// it has to land, in jump order.
pub fn stunt_jumps<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let script = scripts.script(STUNT_JUMP_SCRIPT)?;
    let missing = || CodecError::new(format!("`{STUNT_JUMP_SCRIPT}` registers no stunt jumps"));
    // The script fills one array of points per corner, then registers every
    // jump from the arrays in a loop.
    let corners = script
        .events
        .iter()
        .find_map(|event| match &event.action
        {
            Action::Native { arguments, .. } if arguments.len() == STUNT_JUMP_ARGUMENTS =>
            {
                zone_corners(arguments)
            }
            _ => None,
        })
        .ok_or_else(missing)?;
    let [take_off, across, landing, landing_across] = corners.map(|corner| return element_points(&script, corner));
    let mut jumps = Vec::with_capacity(take_off.len());
    for (index, corner) in &take_off
    {
        // The jumps must be numbered from zero without a gap, or the markers
        // would name the wrong jumps.
        let jump = i32::try_from(jumps.len()).unwrap_or(i32::MAX);
        let no_zone = |zone: &str| return CodecError::new(format!("`{STUNT_JUMP_SCRIPT}` has no {zone} zone for jump {jump}"));
        let start = across.get(index).filter(|_| *index == jump).map(|across| return middle(corner, across));
        let end = landing.get(index).zip(landing_across.get(index)).map(|(corner, across)| return middle(corner, across));
        jumps.push(Span { start: start.ok_or_else(|| return no_zone("take-off"))?, end: end.ok_or_else(|| return no_zone("landing"))? });
    }
    if jumps.is_empty()
    {
        return Err(missing());
    }
    return Ok(ItemPlaces::Spans(jumps));
}

fn middle([x, y]: &Point, [across_x, across_y]: &Point) -> Point
{
    return [f64::midpoint(*x, *across_x), f64::midpoint(*y, *across_y)];
}

/// The arrays with the two corners of the take-off zone and the two of the landing
/// zone. The fifth point of a stunt jump is where the camera stands.
fn zone_corners(arguments: &[Operand]) -> Option<[Root; 4]>
{
    let array_at = |first: usize| {
        return match arguments.get(first)
        {
            Some(Operand::Word(Place { root, word: 0, .. })) => Some(*root),
            _ => None,
        };
    };
    return Some([array_at(0)?, array_at(3)?, array_at(6)?, array_at(9)?]);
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
    let mut positions: Vec<(Point, Option<f64>)> = Vec::new();
    for event in scripts.events(PICKUP_SCRIPT)?
    {
        // Creating a pickup: model, type, a flag, then its position.
        if let Action::Native { arguments, .. } = event?.action
            && let [Operand::Integer(model), _, _, position @ ..] = arguments.as_slice()
            && *model == wanted
            && position.len() >= 3
        {
            let place = constant_point(position).ok_or_else(|| {
                return CodecError::new(format!(
                    "`{PICKUP_SCRIPT}` computes the position of {bird} {}",
                    positions.len()
                ));
            })?;
            positions.push((place, constant_height(position)));
        }
    }
    if positions.is_empty()
    {
        return Err(CodecError::new(format!("`{PICKUP_SCRIPT}` creates no {bird}s")));
    }
    return Ok(ItemPlaces::Raised(positions));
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

/// The middle of each bridge that can be flown under, in the order of its flags in a save.
/// The script watches a box on either side of a bridge, and sets the flag of the bridge
/// right after it saw somebody come out at one of them.
pub fn bridges<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let mut sides: BTreeMap<i32, Vec<Point>> = BTreeMap::new();
    let mut last_box = None;
    for event in scripts.events(BRIDGE_SCRIPT)?
    {
        match event?.action
        {
            Action::Native { hash, arguments } => last_box = watched_box(hash, &arguments).or(last_box),
            Action::Store {
                place: Place { root: Root::Global(_), element: Element::At(bridge), word: 0 },
                words,
            } if words == [Operand::Integer(1)] => sides.entry(bridge).or_default().extend(last_box),
            _ => (),
        }
    }
    let mut bridges = Vec::with_capacity(sides.len());
    for (bridge, sides) in &sides
    {
        // The flags are numbered from zero without a gap, or a marker would stand at another bridge.
        let is_next = usize::try_from(*bridge).is_ok_and(|bridge| return bridge == bridges.len());
        let ends = sides.first().zip(sides.last()).filter(|_| return is_next);
        let (one, other) = ends.ok_or_else(|| {
            return CodecError::new(format!("`{BRIDGE_SCRIPT}` has no place for bridge {}", bridges.len()));
        })?;
        bridges.push(middle(one, other));
    }
    if bridges.is_empty()
    {
        return Err(CodecError::new(format!("`{BRIDGE_SCRIPT}` watches no bridges")));
    }
    return Ok(ItemPlaces::Listed(bridges));
}

/// The middle of the box a script asks about.
fn watched_box(hash: u32, arguments: &[Operand]) -> Option<Point>
{
    let position = arguments.get(1..)?;
    let one = constant_point(position)?;
    return match hash
    {
        IS_IN_BOX => Some(one),
        IS_IN_SLANTED_BOX => Some(middle(&one, &constant_point(position.get(3..)?)?)),
        _ => None,
    };
}

/// All helicopter tours start at the same landing place. The script begins with the spots
/// at which its helicopters stand.
pub fn helicopter_tours<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    for event in scripts.events(HELICOPTER_TOUR_SCRIPT)?
    {
        if let Some((_, place)) = stored_point(&event?)
        {
            return Ok(ItemPlaces::Listed(vec![place; HELICOPTER_TOURS]));
        }
    }
    return Err(CodecError::new(format!("`{HELICOPTER_TOUR_SCRIPT}` has no place for its helicopters")));
}
