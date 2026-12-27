//! Where a vehicle is found that starts a job. The jobs begin in any vehicle of
//! the right kind, wherever it is, so each has several places: where the game
//! parks such a vehicle, where its trains stop, and the districts with the most
//! taxis. The best place of a job comes first.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Vehicle jobs".

use Found::{AtStations, InBusinessDistricts, Parked};

use super::level::{ZONE_FILE, Zone, placement_sources, zones};
use super::parked_cars::{COMMANDS, ParkedCar, archived_records, placed, scripted};
use super::script::{Argument, Call, SET_ZONE_POPULATION_TYPE, Script};
use super::{Marker, MarkerPositions, ReadFile, SCRIPT_FILE, named, required};
use crate::CodecError;
use crate::archive::ReadArchive;
use crate::areas::MapArea;
use crate::closed_areas::{military_zones, program_file, unopened_parts};
use std::collections::BTreeMap;

/// The codec that answers with these places.
pub const VEHICLE_JOB_CODEC: &str = "gta-sa.vehicle-job-positions";

/// The line of the trains. The others are for trams and for missions.
const TRACK_FILE: &str = "data/paths/tracks.dat";

/// How the vehicle of a job is found.
enum Found
{
    /// It is parked: the models that start the job.
    Parked(&'static [i32]),
    AtStations,
    InBusinessDistricts,
}

/// What the main script asks for before it offers each job. Of the two fire
/// trucks it takes the one without a ladder only. The police job starts in every
/// vehicle of the police and the army, and in a Hunter.
const JOBS: [(&str, Found); 6] = [
    ("taxi-driver", InBusinessDistricts),
    ("paramedic", Parked(&[416])),
    ("firefighter", Parked(&[407])),
    ("vigilante", Parked(&[596, 597, 598, 599, 523, 427, 601, 490, 528, 432, 433, 425])),
    ("freight-train", AtStations),
    ("pimping", Parked(&[575])),
];

/// As many places as a map shows for one item.
const MOST_PLACES: usize = 12;

/// Vehicles of one job this close to each other, in units, stand in one yard.
const YARD: f64 = 100.0;

/// The population type of a business district, the first of `popcycle.dat`.
const BUSINESS: i32 = 0;

/// What the places come from, to notice when it changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VehicleJobSources
{
    pub files: Vec<String>,
    /// The parked cars of the game's archive, as it stores them.
    pub archived: Vec<u8>,
}

/// The sources of [`vehicle_job_positions`].
///
/// # Errors
///
/// When the archive or the game's list of map files is missing.
pub fn vehicle_job_sources(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<VehicleJobSources, CodecError>
{
    let mut files = [SCRIPT_FILE, ZONE_FILE, TRACK_FILE].map(str::to_string).to_vec();
    files.extend(program_file(read).map(str::to_string));
    files.extend(placement_sources(read)?);
    return Ok(VehicleJobSources { files, archived: archived_records(read_archive)? });
}

/// Where each job can be begun: up to twelve places under the id of its item.
/// Those in the part of the map that is open from the start come first, then
/// those whose vehicle is there most surely.
///
/// # Errors
///
/// When a file is missing, or none of the jobs has a place.
pub fn vehicle_job_positions(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<MarkerPositions, CodecError>
{
    // The program is the largest file by far, so it is read before the others are
    // in memory.
    let map = Openings::read(read)?;
    let script = Script::read(required(read, SCRIPT_FILE)?);
    // The script is long, so it is gone through once for all the questions.
    let calls = script.calls(&[COMMANDS.as_slice(), &[&SET_ZONE_POPULATION_TYPE]].concat());
    let cars = [scripted(&script, &calls), placed(read, read_archive)?].concat();
    let mut markers = Vec::new();
    for (job, found) in &JOBS
    {
        let places = match found
        {
            Parked(models) => parked(&cars, models),
            AtStations => stations(&required(read, TRACK_FILE)?),
            InBusinessDistricts => business_districts(&calls, &zones(read)?),
        };
        let places = map.in_order(places).into_iter().take(MOST_PLACES);
        markers.extend(places.map(|place| return Marker::new(*job, place)));
    }
    if markers.is_empty()
    {
        return Err(CodecError::new(format!(
            "codec `{VEHICLE_JOB_CODEC}` finds none of its places in `{SCRIPT_FILE}` and the map files"
        )));
    }
    return Ok(named(markers));
}

/// When the player may be where.
struct Openings
{
    /// The parts the story opens, in the order it opens them. The later one
    /// reaches into the earlier.
    unopened: Vec<MapArea>,
    military: Vec<MapArea>,
}

impl Openings
{
    fn read(read: ReadFile<'_>) -> Result<Self, CodecError>
    {
        return Ok(Self {
            // They only sort the places. A program without them is no reason to
            // show none.
            unopened: unopened_parts(read).unwrap_or_default(),
            military: military_zones(read)?,
        });
    }

    /// The places outside the military zones, the earliest open first. Places
    /// that open together keep their order.
    fn in_order(&self, places: Vec<[f64; 2]>) -> Vec<[f64; 2]>
    {
        let is_guarded = |place: [f64; 2]| return self.military.iter().any(|zone| return zone.is_around(place));
        let mut open: Vec<[f64; 2]> = places.into_iter().filter(|place| return !is_guarded(*place)).collect();
        open.sort_by_key(|place| return self.unopened.iter().rposition(|part| return part.is_around(*place)));
        return open;
    }
}

/// The yards where one of the models is parked, the surest first.
fn parked(cars: &[ParkedCar], models: &[i32]) -> Vec<[f64; 2]>
{
    let doubt = |car: &ParkedCar| return (car.can_be_left_out, car.locked_chance);
    let mut fitting: Vec<&ParkedCar> = cars.iter().filter(|car| return models.contains(&car.model)).collect();
    fitting.sort_by_key(|car| return doubt(car));
    let mut yards: Vec<&ParkedCar> = Vec::new();
    for car in fitting
    {
        let Some(yard) = yards.iter_mut().find(|yard| return ground_between(yard, car) < YARD) else
        {
            yards.push(car);
            continue;
        };
        // The cars on the street are easier to get at than those in the garage
        // below them.
        if doubt(car) == doubt(yard) && height(car) > height(yard)
        {
            *yard = car;
        }
    }
    return yards.iter().map(|car| return place(car)).collect();
}

fn place(car: &ParkedCar) -> [f64; 2]
{
    let [x, y, _] = car.point;
    return [x, y];
}

fn height(car: &ParkedCar) -> f64
{
    let [_, _, height] = car.point;
    return height;
}

fn ground_between(left: &ParkedCar, right: &ParkedCar) -> f64
{
    let ([left_x, left_y], [right_x, right_y]) = (place(left), place(right));
    return (left_x - right_x).hypot(left_y - right_y);
}

/// The stations of the line: a row is a point of the track, `x`, `y`, `z` and
/// whether trains stop there.
fn stations(track: &[u8]) -> Vec<[f64; 2]>
{
    let text = String::from_utf8_lossy(track);
    return text
        .lines()
        .filter_map(|line| {
            let [x, y, _, stops] = line.split_whitespace().collect::<Vec<_>>()[..] else
            {
                return None;
            };
            return (stops != "0").then_some([x.parse().ok()?, y.parse().ok()?]);
        })
        .collect();
}

/// The business districts, those with the most ground first. No taxi is parked
/// anywhere, but nowhere else are so many of the cars that drive by taxis. A
/// district of several boxes is marked in the middle of its largest.
fn business_districts(calls: &[Call], zones: &[Zone]) -> Vec<[f64; 2]>
{
    let mut districts: BTreeMap<&str, Vec<&Zone>> = BTreeMap::new();
    for call in calls.iter().filter(|call| return call.is(&SET_ZONE_POPULATION_TYPE))
    {
        let [Argument::Label(name), Argument::Integer(BUSINESS)] = call.arguments.as_slice() else
        {
            continue;
        };
        if let Some(zone) = zones.iter().find(|zone| return zone.name.eq_ignore_ascii_case(name))
        {
            districts.entry(&zone.text_key).or_default().push(zone);
        }
    }
    let mut middles: Vec<(f64, [f64; 2])> = districts
        .values()
        .filter_map(|boxes| {
            let largest = boxes.iter().max_by(|left, right| return ground(left).total_cmp(&ground(right)))?;
            return Some((boxes.iter().map(|zone| return ground(zone)).sum(), largest.centre()));
        })
        .collect();
    middles.sort_by(|(left, _), (right, _)| return right.total_cmp(left));
    return middles.into_iter().map(|(_, middle)| return middle).collect();
}

fn ground(zone: &Zone) -> f64
{
    let [west, south] = zone.lowest;
    let [east, north] = zone.highest;
    return (east - west) * (north - south);
}
