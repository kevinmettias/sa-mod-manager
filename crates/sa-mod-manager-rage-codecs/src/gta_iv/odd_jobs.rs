//! Where the side jobs of the game and its episodes are: exports, thefts,
//! deliveries, assassinations, races and gang and drug wars.

use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, all_at, in_turn, named, numbered};
use super::script_places::{
    Point, array_points, blip_array_points, blip_points_by_case, only_settled_blip,
    point_arrays, points_in_turn, record_points_by_case,
};
use super::scripts::{Script, Scripts};
use super::world_tables::{MapIcon, WorldTables};

const EXPORTS: [&str; 10] = [
    "banshee", "cavalcade", "feltzer", "intruder", "patriot", "pmp_600", "sabre_gt", "nrg_900",
    "pcj_600", "sanchez",
];
/// Brucie's races, in the order his script numbers them.
const RACES: [&str; 9] = [
    "south_broker",
    "south_algonquin",
    "north_alderney",
    "star_junction",
    "road_to_bohan",
    "elevated",
    "airport_run",
    "dukes_boulevard",
    "south_alderney",
];
const ASSASSINATIONS: usize = 9;
/// The script has a tenth place that belongs to no assassination.
const ASSASSINATION_CASES: usize = 10;
const DRUG_DELIVERIES: usize = 10;
const CAR_THEFTS: usize = 30;
const BIKE_THEFTS: usize = 10;
const BIKE_RACES: usize = 12;
const GANG_WARS: usize = 25;
const DRUG_WARS: usize = 25;
/// The script of each of Stubbs' jobs, by the number a save gives the job. The
/// third job is at one of seven places, drawn when it starts.
const DIRTY_LAUNDRY: [Option<&str>; 5] = [
    Some("stubbs3m7.sco"),
    Some("stubbs3m4.sco"),
    None,
    Some("stubbs3m5.sco"),
    Some("stubbs3m1.sco"),
];

/// Ten cars, and the order they are wanted in is drawn for every game. What
/// stays the same is where all of them are delivered.
pub fn exotic_exports<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let delivery = only_settled_blip(&scripts.script("roman10m.sco")?);
    return named(
        "the Exotic Exports",
        EXPORTS.map(|car| return (format!("export-{car}"), delivery)),
    );
}

/// Where each target is.
pub fn assassinations<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let targets = by_case(&scripts.script("bell3m.sco")?, ASSASSINATION_CASES)?;
    return named(
        "the assassinations",
        (1..=ASSASSINATIONS)
            .zip(targets)
            .map(|(number, target)| return (format!("assassination-{number}"), Some(target))),
    );
}

/// Where each of Little Jacob's jobs is.
pub fn drug_deliveries<S: FileSource>(scripts: &Scripts<'_, S>)
-> Result<ItemPlaces, CodecError>
{
    let jobs = by_case(&scripts.script("jacob3m.sco")?, DRUG_DELIVERIES)?;
    return in_turn("drug_deliveries", DRUG_DELIVERIES, &jobs);
}

fn by_case(script: &Script, count: usize) -> Result<Vec<Point>, CodecError>
{
    return blip_points_by_case(script, count)
        .ok_or_else(|| CodecError::new(format!("the script has no {count} places to choose from")));
}

/// Stevie's cars are drawn in another order in every game and stand in other
/// places; all of them go to his garage.
pub fn car_thefts<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let garage = WorldTables::read(scripts)?.first_with(&[MapIcon::Garage]);
    return all_at("car_thefts", CAR_THEFTS, garage);
}

/// The start of each of Brucie's races.
pub fn races<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let script = scripts.script("brucie5m.sco")?;
    let starts = point_arrays(&script)
        .into_iter()
        .map(|array| return array_points(&script, array))
        .find(|points| return points.len() == RACES.len())
        .unwrap_or_default();
    return named(
        "the races",
        RACES.into_iter().zip(starts).map(|(name, start)| return (format!("race-{name}"), Some(start))),
    );
}

/// Where each bike for Angus stands.
pub fn bike_thefts<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let script = scripts.script("jim3m.sco")?;
    let bikes = points_in_turn(&script, BIKE_THEFTS)
        .ok_or_else(|| CodecError::new("`jim3m.sco` does not place ten bikes"))?;
    return in_turn("tlad_bike_thefts", BIKE_THEFTS, &bikes);
}

pub fn dirty_laundry<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let places = (0..).zip(DIRTY_LAUNDRY).map(|(number, script)| {
        let start = script.and_then(|name| return scripts.first_blip(name));
        return (numbered("tlad_dirty_laundry", number), start);
    });
    return named("Stubbs' dirty laundry", places);
}

/// The game counts the wars that are won, not where. A war breaks out at one
/// of ten places, so the wars are shown at those in turn.
pub fn gang_wars<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let places = blip_array_points(&scripts.script("gangwarc.sco")?);
    return in_turn("tlad_gang_wars", GANG_WARS, &places);
}

/// As the gang wars: any win counts, at one of ten places.
pub fn drug_wars<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let places = blip_array_points(&scripts.script("drugwarscontrol.sco")?);
    return in_turn("tbogt_drug_wars", DRUG_WARS, &places);
}

/// The start of each bike race.
pub fn bike_races<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    return listed_records(scripts, "racelauncher.sco", BIKE_RACES);
}

/// The take-off point of each base jump.
pub fn base_jumps<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    const BASE_JUMPS: usize = 15;
    return listed_records(scripts, "basejumplauncher.sco", BASE_JUMPS);
}

fn listed_records<S: FileSource>(
    scripts: &Scripts<'_, S>,
    name: &str,
    count: usize,
) -> Result<ItemPlaces, CodecError>
{
    let points = record_points_by_case(&scripts.script(name)?, count)
        .ok_or_else(|| CodecError::new(format!("`{name}` does not describe {count} places")))?;
    return Ok(ItemPlaces::Listed(points));
}
