//! What there is to do that no checklist counts: pool tables, arcade machines,
//! dance floors, strip clubs, casinos, basketball courts, cranes and the like.
//! Most of it is an object of the map that a script waits beside. One that stands
//! in an interior is at the doors outside that lead there.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Things to do".

use Found::{Buildings, Cranes, Flights, Lowriders, Objects, Stations};

use super::entrances::{Entrance, distance, doors_named, entrances, flat, street_doors};
use super::level::{LEVEL_FILE, LevelFile};
use super::placed_objects::{PlacedObject, placed_objects};
use super::script::{Argument, CREATE_MARKER, CREATE_OBJECT, IS_NEAR_IN_PLANE, IS_NEAR_OBJECT, Script};
use super::vehicle_jobs::{TRACK_FILE, stations};
use super::{ArchivedSources, MarkerPositions, ReadFile, SCRIPT_FILE, STREAMED_SCRIPTS, Spot, listed_spots, required};
use crate::CodecError;
use crate::archive::ReadArchives;
use crate::text_file::{TEXT_FILE, TextFile};

/// The codec that answers with these places.
pub const ACTIVITY_CODEC: &str = "gta-sa.activity-positions";

/// Objects of one kind that stand closer than this are one place.
const TOGETHER: f64 = 40.0;

/// A model, and what the player finds there: one of them, and several.
struct Thing(&'static str, &'static str, &'static str);

/// Something that is not counted.
const fn just(model: &'static str, what: &'static str) -> Thing
{
    return Thing(model, what, what);
}

enum Found
{
    Objects(&'static [Thing]),
    /// The buildings whose doors have these names, and what of these things stands
    /// in their interior.
    Buildings(&'static [&'static str], &'static [Thing]),
    Lowriders,
    Cranes,
    Flights,
    Stations,
}

struct Activity
{
    id: &'static str,
    found: Found,
    /// What to say of a place that has nothing of its own to say.
    note: Option<&'static str>,
}

const fn activity(id: &'static str, found: Found, note: Option<&'static str>) -> Activity
{
    return Activity { id, found, note };
}

const ACTIVITIES: [Activity; 14] = [
    activity("arcade-machine", Objects(&ARCADE), None),
    activity("pool-table", Objects(&[Thing("k_pooltablesm", "pool table", "pool tables")]), None),
    activity("dance-floor", Buildings(&["BAR1"], &[]), Some("Dance to the beat")),
    activity("strip-club", Buildings(&["LASTRIP", "STRIP2", "PDOMES", "PDOMES2"], &[]), None),
    activity("lowrider-meet", Lowriders, Some("Come in a lowrider and bounce it to the beat for a stake")),
    activity("casino", Buildings(&["TRICAS", "MAFCAS", "CASINO2"], &GAMBLING), None),
    activity("betting-shop", Buildings(&["GENOTB"], &[]), Some("Bet on the horses")),
    activity("basketball-court", Objects(&HOOPS), Some("Pick the ball up and throw")),
    activity("exercise", Objects(&EXERCISE), None),
    activity("food-stand", Objects(&FOOD), None),
    activity("vending-machine", Objects(&VENDING), None),
    activity("crane", Cranes, Some("Step into the cabin to work it")),
    activity("flight", Flights, Some("Buy a ticket to another airport")),
    activity("train-station", Stations, Some("Board a train, or drive one")),
];

const ARCADE: [Thing; 7] = [
    just("cj_coin_op_2", "Duality"),
    just("cj_coin_op_3", "They Crawled From Uranus"),
    just("swank_console", "They Crawled From Uranus"),
    just("cj_coin_op_1", "Let's Get Ready to Bumble"),
    just("snesish", "Let's Get Ready to Bumble"),
    just("cj_coin_op", "Go Go Space Monkey"),
    just("low_console", "Go Go Space Monkey"),
];
const GAMBLING: [Thing; 6] = [
    just("roulette_tbl", "roulette"),
    just("blck_jack", "blackjack"),
    just("wheel_o_fortune", "wheel of fortune"),
    just("neil_slot", "video poker"),
    just("cj_slot_bank", "slot machines"),
    just("kb_bandit_u", "slot machines"),
];
const HOOPS: [Thing; 4] = [
    Thing("bskball_lax", "hoop", "hoops"),
    Thing("bskballhub_lax01", "hoop", "hoops"),
    Thing("vgsxrefbballnet", "hoop", "hoops"),
    Thing("vgsxrefbballnet2", "hoop", "hoops"),
];
const EXERCISE: [Thing; 4] = [
    just("gym_bench1", "weight bench"),
    just("gym_mat1", "dumbbells"),
    just("gym_bike", "exercise bike"),
    just("gym_treadmill", "treadmill"),
];
const FOOD: [Thing; 3] =
    [just("chillidogcart", "chilli dogs"), just("noodlecart_prop", "noodles"), just("icescart_prop", "ice cream")];
const VENDING: [Thing; 7] = [
    just("cj_ext_sprunk", "Sprunk"),
    just("cj_sprunk1", "Sprunk"),
    just("vendmach", "Sprunk"),
    just("cj_ext_candy", "candy"),
    just("cj_candyvendor", "candy"),
    just("vendin3", "candy"),
    just("vendmachfd", "candy"),
];

const LOWRIDER_SCRIPT: &str = "LOWRCON";
const CRANE_SCRIPT: &str = "CRANES";
const FLIGHT_SCRIPT: &str = "ADPLANE";

/// What the places come from.
///
/// # Errors
///
/// When a file of the game or one of its archives is missing.
pub fn activity_sources(read: ReadFile<'_>, read_archives: ReadArchives<'_>) -> Result<ArchivedSources, CodecError>
{
    let level = LevelFile::read(read)?;
    let mut files = [SCRIPT_FILE, STREAMED_SCRIPTS, TRACK_FILE, TEXT_FILE, LEVEL_FILE].map(str::to_string).to_vec();
    files.extend(level.definitions);
    files.extend(level.placements);
    let placed = placed_objects(read, read_archives, &models())?;
    let numbers = placed.iter().flat_map(|object| return [object.place.as_slice(), &[f64::from(object.interior)]].concat());
    return Ok(ArchivedSources { files, archived: numbers.flat_map(f64::to_le_bytes).collect() });
}

/// Every such place, under the name of what there is to do.
///
/// # Errors
///
/// When a file is missing, or the game has none of these places.
pub fn activity_positions(read: ReadFile<'_>, read_archives: ReadArchives<'_>) -> Result<MarkerPositions, CodecError>
{
    let objects = placed_objects(read, read_archives, &models())?;
    let doors = entrances(read)?;
    let text = required(read, TEXT_FILE)?;
    let text = TextFile::read(&text)?;
    let script = Script::read(required(read, SCRIPT_FILE)?);
    let mut spots = Vec::new();
    for activity in &ACTIVITIES
    {
        let places = match activity.found
        {
            Objects(things) => with_objects(things, &objects, &doors, &text),
            Buildings(names, things) =>
            {
                let buildings = names.iter().map(|name| return (doors_named(&doors, name), in_interior(name, things, &objects, &doors)));
                buildings.flat_map(|(entries, what)| return entries.into_iter().map(move |door| return (door, what.clone()))).map(|(door, what)| return in_building(door, what, &text)).collect()
            }
            Lowriders => near_points(&Script::read(required(read, STREAMED_SCRIPTS)?), LOWRIDER_SCRIPT).into_iter().take(1).map(unnamed).collect(),
            Cranes => cranes(&script).into_iter().map(unnamed).collect(),
            Flights => flights(&script).into_iter().map(unnamed).collect(),
            Stations => stations(&required(read, TRACK_FILE)?).into_iter().map(unnamed).collect(),
        };
        spots.extend(places.into_iter().map(|place| {
            let note = place.note.or_else(|| return activity.note.map(str::to_string));
            return Spot { id: activity.id, note, ..place };
        }));
    }
    if spots.is_empty()
    {
        return Err(CodecError::new(format!("codec `{ACTIVITY_CODEC}` finds nothing to do in the map files and `{SCRIPT_FILE}`")));
    }
    return Ok(listed_spots(spots));
}

fn models() -> Vec<&'static str>
{
    let things = ACTIVITIES.iter().filter_map(|activity| {
        return match activity.found
        {
            Objects(things) | Buildings(_, things) => Some(things),
            _ => None,
        };
    });
    return things.flatten().map(|Thing(model, ..)| return *model).collect();
}

fn unnamed(place: [f64; 2]) -> Spot
{
    return Spot::new("", place);
}

fn in_building(door: &Entrance, what: Option<String>, text: &TextFile<'_>) -> Spot
{
    let note: Vec<String> = what.into_iter().chain(door.access()).collect();
    return Spot {
        name: text.text(&door.name),
        note: (!note.is_empty()).then(|| return note.join(". ")),
        ..Spot::new("", door.on_the_map())
    };
}

/// Where these objects are: outside each group of them, and for those in an
/// interior every door that leads there.
fn with_objects(things: &[Thing], objects: &[PlacedObject], doors: &[Entrance], text: &TextFile<'_>) -> Vec<Spot>
{
    let is_meant = |object: &&PlacedObject| return things.iter().any(|Thing(model, ..)| return *model == object.model);
    let (outside, inside): (Vec<&PlacedObject>, Vec<&PlacedObject>) =
        objects.iter().filter(is_meant).partition(|object| return object.is_outside());
    let mut groups: Vec<Vec<&PlacedObject>> = Vec::new();
    for object in outside
    {
        let is_near = |group: &&mut Vec<&PlacedObject>| {
            return group.iter().any(|other| return distance(other.place, object.place) < TOGETHER);
        };
        match groups.iter_mut().find(is_near)
        {
            Some(group) => group.push(object),
            None => groups.push(vec![object]),
        }
    }
    let mut spots: Vec<Spot> = groups
        .iter()
        .filter_map(|group| return Some(Spot { note: Some(told(things, group)), ..Spot::new("", flat(group.first()?.place)) }))
        .collect();
    let mut rooms: Vec<(&Entrance, Vec<&PlacedObject>)> = Vec::new();
    for object in inside
    {
        for door in street_doors(doors, object.place, Some(object.interior))
        {
            match rooms.iter_mut().find(|(known, _)| return *known == door)
            {
                Some((_, there)) => there.push(object),
                None => rooms.push((door, vec![object])),
            }
        }
    }
    spots.extend(rooms.iter().map(|(door, there)| return in_building(door, Some(told(things, there)), text)));
    return spots;
}

/// What of these things stands in the interior of a building.
fn in_interior(name: &str, things: &[Thing], objects: &[PlacedObject], doors: &[Entrance]) -> Option<String>
{
    let inner = doors.iter().find(|door| return !door.is_outside() && door.is_named(name))?;
    let is_there = |object: &&PlacedObject| return object.interior == inner.interior && things.iter().any(|Thing(model, ..)| return *model == object.model);
    let there: Vec<&PlacedObject> = objects.iter().filter(is_there).collect();
    return (!there.is_empty()).then(|| return told(things, &there));
}

/// What is there, in the order of `things`: `3 pool tables`, `Duality, Go Go
/// Space Monkey`.
fn told(things: &[Thing], there: &[&PlacedObject]) -> String
{
    let mut words: Vec<String> = Vec::new();
    let mut told: Vec<&str> = Vec::new();
    for Thing(_, one, many) in things
    {
        let is_this = |object: &&&PlacedObject| return things.iter().any(|Thing(model, name, _)| return name == one && *model == object.model);
        let count = there.iter().filter(is_this).count();
        if count == 0 || told.contains(one)
        {
            continue;
        }
        told.push(one);
        words.push(match count
        {
            _ if one == many => (*one).to_string(),
            1 => format!("1 {one}"),
            _ => format!("{count} {many}"),
        });
    }
    let text = words.join(", ");
    let mut letters = text.chars();
    return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
}

/// The points that a script waits for the player at.
fn near_points(script: &Script, name: &str) -> Vec<[f64; 2]>
{
    let calls = script.named(name, &[&IS_NEAR_IN_PLANE]).concat();
    return calls.iter().filter_map(|call| return script.point(call, 1)).map(flat).collect();
}

/// The cranes: two kinds wait at a point, and that of the docks at an object,
/// which another script puts there.
fn cranes(script: &Script) -> Vec<[f64; 2]>
{
    let mut places = near_points(script, CRANE_SCRIPT);
    let waits = script.named(CRANE_SCRIPT, &[&IS_NEAR_OBJECT]).concat();
    let objects: Vec<&Argument> = waits.iter().filter_map(|call| return call.arguments.get(1)).collect();
    let created = script.calls(&[&CREATE_OBJECT]);
    let placed = created.iter().filter(|call| return call.arguments.last().is_some_and(|object| return objects.contains(&object)));
    places.extend(placed.filter_map(|call| return script.point(call, 1)).map(flat));
    return places;
}

/// The ticket machines of the airports.
fn flights(script: &Script) -> Vec<[f64; 2]>
{
    let calls = script.named(FLIGHT_SCRIPT, &[&CREATE_MARKER]).concat();
    return calls.iter().filter_map(|call| return script.point(call, 0)).map(flat).collect();
}
