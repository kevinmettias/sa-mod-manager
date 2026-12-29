//! How scripts keep the places they work with, and how to find those places:
//! map blips, created characters, arrays of points and one point per case of a
//! switch.
//!
//! A script gives a blip its coordinates as constants, through a variable or
//! through a function's parameters. A variable counts only when every point
//! the script stores in it is at the same spot. Everything else is worked out
//! while the game runs and is not followed.

use std::collections::{BTreeMap, BTreeSet};

use crate::CodecError;
use crate::script::{Action, Element, Operand, Place, Root, ScriptEvent};

use super::scripts::Script;

/// `ADD_BLIP_FOR_COORD` and `ADD_BLIP_FOR_CONTACT`: a position, then where to
/// keep the blip. Scripts call functions of the game by these numbers.
const BLIP_NATIVES: [u32; 2] = [0x3E7D_3074, 0x7C67_1162];
/// `CREATE_CHAR`: a kind and a model, then a position.
const CREATE_CHARACTER: u32 = 0x4A67_3763;
/// `CREATE_CAR`: a model, then a position.
const CREATE_CAR: u32 = 0x2F1D_6843;
/// The map is a square of this half side around the origin.
const HALF_WORLD: f32 = 3000.0;
/// Points closer than this are the same spot: a door and the pavement in front
/// of it.
const SAME_SPOT: f64 = 10.0;

pub(super) type Point = [f64; 2];

/// The place given by the first operands, when they are constants. Scripts
/// mark a place they do not use with zeroes or with -1.
pub(super) fn constant_point(operands: &[Operand]) -> Option<Point>
{
    let [Operand::Float(x), Operand::Float(y), ..] = operands else
    {
        return None;
    };
    let is_unused = [0.0, -1.0].iter().any(|unused| {
        return [x, y].into_iter().all(|value| return value.total_cmp(unused).is_eq());
    });
    let is_on_map = x.abs() <= HALF_WORLD && y.abs() <= HALF_WORLD;
    return (is_on_map && !is_unused).then(|| [f64::from(*x), f64::from(*y)]);
}

/// How high the place given by the first operands is, when that is a constant as well.
pub(super) fn constant_height(operands: &[Operand]) -> Option<f64>
{
    return match operands.get(2)
    {
        Some(Operand::Float(height)) => Some(f64::from(*height)),
        _ => None,
    };
}

/// The place two following words are read from.
fn read_place(operands: &[Operand]) -> Option<Place>
{
    let [Operand::Word(x), Operand::Word(y), ..] = operands else
    {
        return None;
    };
    return (x.after(1) == *y).then_some(*x);
}

/// A constant point that an event stores, and where it stores it.
pub(super) fn stored_point(event: &ScriptEvent) -> Option<(Place, Point)>
{
    let Action::Store { place, words } = &event.action else
    {
        return None;
    };
    return Some((*place, constant_point(words)?)).filter(|_| return words.len() == 3);
}

/// The points a script keeps in variables that never hold another place.
#[derive(Default)]
struct SettledPoints(BTreeMap<Place, Option<Point>>);

impl SettledPoints
{
    fn of(script: &Script) -> Self
    {
        let mut points = Self::default();
        script.events.iter().for_each(|event| points.note(event));
        return points;
    }

    fn note(&mut self, event: &ScriptEvent)
    {
        let Some((place, point)) = stored_point(event) else
        {
            return;
        };
        let [new_x, new_y] = point;
        self.0
            .entry(place)
            .and_modify(|kept: &mut Option<Point>| {
                *kept = kept.filter(|[x, y]| return (x - new_x).hypot(y - new_y) < SAME_SPOT);
            })
            .or_insert(Some(point));
    }

    fn at(&self, place: Place) -> Option<Point>
    {
        return self.0.get(&place).copied().flatten();
    }
}

/// Finds the blips of a script while it is read.
#[derive(Default)]
struct BlipFinder
{
    settled: SettledPoints,
    /// Which parameters of a function are the position of a blip. Such a blip
    /// is found at the call that gives the position.
    makers: BTreeMap<usize, BTreeSet<usize>>,
}

impl BlipFinder
{
    /// The place of the blip an event makes, when it can be told.
    fn read(&mut self, event: &ScriptEvent) -> Option<Point>
    {
        self.settled.note(event);
        let positions: Vec<&[Operand]> = match &event.action
        {
            Action::Native { hash, arguments } if BLIP_NATIVES.contains(hash) =>
            {
                vec![arguments.as_slice()]
            }
            Action::Call { function, arguments } => self
                .makers
                .get(function)
                .into_iter()
                .flatten()
                .filter_map(|first| return arguments.get(*first..))
                .collect(),
            _ => return None,
        };
        let mut found = None;
        for position in positions
        {
            let place = read_place(position);
            found = found
                .or_else(|| return constant_point(position))
                .or_else(|| return self.settled.at(place?));
            if let Some(Place { root: Root::Frame(first), element: Element::None, .. }) = place
                && let Ok(first) = usize::try_from(first)
            {
                self.makers.entry(event.function).or_default().insert(first);
            }
        }
        return found;
    }
}

/// The first place a script marks on the map, in the order of its code. The
/// rest of the script is not read: a story is told in dozens of long ones.
pub(super) fn first_blip(
    events: impl Iterator<Item = Result<ScriptEvent, CodecError>>,
) -> Result<Option<Point>, CodecError>
{
    let mut blips = BlipFinder::default();
    for event in events
    {
        if let Some(point) = blips.read(&event?)
        {
            return Ok(Some(point));
        }
    }
    return Ok(None);
}

/// Where a script creates its first character at a constant place.
pub(super) fn first_character(script: &Script) -> Option<Point>
{
    let settled = SettledPoints::of(script);
    return script.native_calls(CREATE_CHARACTER).find_map(|(_, arguments)| {
        let position = arguments.get(2..)?;
        return constant_point(position).or_else(|| return settled.at(read_place(position)?));
    });
}

/// The constant places where a script creates a car, in the order of the code.
pub(super) fn created_cars(script: &Script) -> Vec<Point>
{
    let settled = SettledPoints::of(script);
    return script
        .native_calls(CREATE_CAR)
        .filter_map(|(_, arguments)| {
            let position = arguments.get(1..)?;
            return constant_point(position).or_else(|| return settled.at(read_place(position)?));
        })
        .collect();
}

/// The variables a script reads the position of a blip from.
fn blip_variables(script: &Script) -> BTreeSet<Place>
{
    return BLIP_NATIVES
        .iter()
        .flat_map(|native| return script.native_calls(*native))
        .filter_map(|(_, arguments)| return read_place(arguments))
        .collect();
}

/// The place a script marks with a blip out of a variable that never holds
/// another point, when there is just one such place.
pub(super) fn only_settled_blip(script: &Script) -> Option<Point>
{
    let settled = SettledPoints::of(script);
    let mut points =
        blip_variables(script).into_iter().filter_map(|place| return settled.at(place));
    return points.next().filter(|_| return points.next().is_none());
}

/// The constant points of the arrays a script takes blip positions from, one
/// array after the other.
pub(super) fn blip_array_points(script: &Script) -> Vec<Point>
{
    let arrays: BTreeSet<Root> = blip_variables(script)
        .into_iter()
        .filter(|place| return place.element != Element::None)
        .map(|place| return place.root)
        .collect();
    return arrays.into_iter().flat_map(|array| return array_points(script, array)).collect();
}

/// The constant points stored in the elements of an array, by index.
pub(super) fn element_points(script: &Script, array: Root) -> BTreeMap<i32, Point>
{
    let mut points = BTreeMap::new();
    for (place, point) in script.events.iter().filter_map(stored_point)
    {
        if let Place { element: Element::At(index), word: 0, .. } = place
            && place.root == array
        {
            points.insert(index, point);
        }
    }
    return points;
}

/// The same from element 0 on, as far as there is no gap.
pub(super) fn array_points(script: &Script, array: Root) -> Vec<Point>
{
    let mut points = element_points(script, array);
    return (0..).map_while(|index| return points.remove(&index)).collect();
}

/// The points a function stores in one variable, in the order of the code, when
/// there are as many as wanted: it chooses one of them by a number it compares
/// with 0, 1 and so on.
pub(super) fn points_in_turn(script: &Script, count: usize) -> Option<Vec<Point>>
{
    let mut choices: BTreeMap<(usize, Place), Vec<Point>> = BTreeMap::new();
    for event in &script.events
    {
        if let Some((place, point)) = stored_point(event)
            && let Place { root: Root::Local(_), element: Element::None, .. } = place
        {
            choices.entry((event.function, place)).or_default().push(point);
        }
    }
    return choices.into_values().find(|points| return points.len() == count);
}

/// The arrays of points a script fills element by element.
pub(super) fn point_arrays(script: &Script) -> BTreeSet<Root>
{
    return script
        .events
        .iter()
        .filter_map(stored_point)
        .filter(|(place, _)| return matches!(place.element, Element::At(_)))
        .map(|(place, _)| return place.root)
        .collect();
}

/// The first point that every case of a switch stores through `into`, for a
/// switch over the numbers from 0 to `count` without a gap.
pub(super) fn points_by_case(
    script: &Script,
    count: usize,
    into: impl Fn(&Place) -> bool,
) -> Option<Vec<Point>>
{
    return script.events.iter().find_map(|event| {
        let Action::Switch(cases) = &event.action else
        {
            return None;
        };
        let starts: BTreeMap<usize, i32> =
            cases.iter().map(|(value, start)| return (*start, *value)).collect();
        if starts.len() != count
        {
            return None;
        }
        let mut points = BTreeMap::new();
        let inside = script.events.iter().filter(|stored| {
            return stored.function == event.function && stored.address > event.address;
        });
        for stored in inside
        {
            if let Some((place, point)) = stored_point(stored)
                && into(&place)
                && let Some((_, value)) = starts.range(..=stored.address).next_back()
            {
                points.entry(*value).or_insert(point);
            }
        }
        let ordered: Vec<Point> = (0..).map_while(|value| return points.remove(&value)).collect();
        return (ordered.len() == count).then_some(ordered);
    });
}

/// The points by case of a switch that go into a variable the script takes the
/// position of a blip from.
pub(super) fn blip_points_by_case(script: &Script, count: usize) -> Option<Vec<Point>>
{
    return blip_variables(script)
        .into_iter()
        .filter(|place| return place.element == Element::None)
        .find_map(|blip| return points_by_case(script, count, |place| return *place == blip));
}

/// The same for every such variable, in the order in which the script marks them.
pub(super) fn blip_choices(script: &Script, count: usize) -> Vec<Vec<Point>>
{
    let mut marked: Vec<Place> = Vec::new();
    for event in &script.events
    {
        if let Action::Native { hash, arguments } = &event.action
            && BLIP_NATIVES.contains(hash)
            && let Some(blip) = read_place(arguments)
            && !marked.contains(&blip)
        {
            marked.push(blip);
        }
    }
    return marked
        .into_iter()
        .filter_map(|blip| return points_by_case(script, count, |place| return *place == blip))
        .collect();
}

/// The points by case of a switch that fill the first words of a record handed
/// to a function.
pub(super) fn record_points_by_case(script: &Script, count: usize) -> Option<Vec<Point>>
{
    return points_by_case(script, count, |place| {
        return matches!(place, Place { root: Root::Pointer(_), element: Element::None, word: 0 });
    });
}
