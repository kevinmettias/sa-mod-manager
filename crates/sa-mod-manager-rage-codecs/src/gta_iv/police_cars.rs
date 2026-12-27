//! Where police cars are parked: at the police stations.
//!
//! The streamed part of the map lists parking places, and marks those that are
//! filled with a police car. `images.txt` names the archives of the map; each
//! has its placements in `<name>_stream0.wpl` and the numbers after it. Format
//! and checks: `docs/formats/gta-iv-save.md`, "Parked police cars".

use std::cell::OnceCell;

use super::areas::read_text;
use super::item_places::{ItemPlaces, named};
use super::script_places::Point;
use super::{cipher, effective_path};
use crate::image_archive::{EntryRange, ImageArchive};
use crate::{CodecError, FileSource, read_u32};

const ARCHIVES: &str = "common/data/images.txt";
const MAP_ARCHIVE: &str = "platformimg:/data/maps/";
/// The parts of the city by their folders, in the order the story opens them.
const REGIONS: [&str; 3] = ["east", "manhat", "jersey"];

const VERSION: u32 = 3;
const HEADER_BYTES: usize = 68;
const OBJECT_BYTES: u64 = 48;
const PARKING_BYTES: usize = 56;
/// Where the header counts the objects, two kinds the game does not use, and
/// the parking places. The lists follow each other in this order.
const OBJECT_COUNT: usize = 4;
const UNUSED_COUNTS: [usize; 2] = [8, 12];
const PARKING_COUNT: usize = 16;
/// Where a parking place says who parks there, and the bit of the police.
const PARKING_FLAGS: usize = 44;
const FOR_POLICE: u32 = 1 << 2;

/// Parking places closer than this belong to one station.
const SAME_STATION: f64 = 60.0;
/// The game does not fill every place each time. With this many, a car is there.
const PLACES_OF_A_STATION: usize = 3;

/// The bytes at the start of an archive that tell it from another: its header
/// and a part of its table.
const TELLING_BYTES: u64 = 4096;

/// An archive of the map.
struct MapArchive
{
    region: &'static str,
    name: String,
    path: String,
}

fn map_archives<S: FileSource>(source: &S) -> Result<Vec<MapArchive>, CodecError>
{
    let list = effective_path(source, ARCHIVES)?
        .ok_or_else(|| return CodecError::new(format!("`{ARCHIVES}` is missing")))?;
    let mut archives = Vec::new();
    for line in read_text(source, &list)?.lines()
    {
        let named = line
            .trim()
            .strip_prefix(MAP_ARCHIVE)
            .and_then(|rest| return rest.split_whitespace().next()?.split_once('/'));
        let Some((folder, name)) = named else
        {
            continue;
        };
        let region = REGIONS.into_iter().find(|region| return region.eq_ignore_ascii_case(folder));
        if let Some(region) = region
            && let Some(path) = effective_path(source, &format!("pc/data/maps/{region}/{name}.img"))?
        {
            archives.push(MapArchive { region, name: name.to_string(), path });
        }
    }
    return Ok(archives);
}

/// What tells whether the archives are still the same: the length and the start
/// of each. Together they have gigabytes, too much to read for that.
///
/// # Errors
///
/// When the list of the archives is missing or an archive cannot be read.
pub fn police_car_sources<S: FileSource>(source: &S) -> Result<Vec<Vec<u8>>, CodecError>
{
    let archives = map_archives(source)?;
    return archives.iter().map(|archive| {
        let length = source.file_len(&archive.path)?.unwrap_or(0);
        let start = usize::try_from(length.min(TELLING_BYTES)).unwrap_or(0);
        let mut telling = source.read_range(&archive.path, 0, start)?;
        telling.extend(length.to_le_bytes());
        return Ok(telling);
    }).collect();
}

/// The police stations with a car to take, as places to begin vigilante work:
/// the islands that are open from the start first, and in each part of the city
/// the most central ones first.
///
/// # Errors
///
/// When the archives cannot be read or have no such place.
pub fn police_cars<S: FileSource>(source: &S) -> Result<ItemPlaces, CodecError>
{
    let key = OnceCell::new();
    let mut spots: Vec<(&str, Point)> = Vec::new();
    for MapArchive { region, name, path } in map_archives(source)?
    {
        let archive = ImageArchive::open(source, &path, || {
            // The key is looked for in the game's program; once is enough.
            return match key.get()
            {
                Some(known) => Ok(known),
                None => cipher(source).map(|found| return key.get_or_init(|| return found)),
            };
        })?;
        let placements =
            (0..).map_while(|number: u32| return archive.entry(&format!("{name}_stream{number}.wpl")));
        for placement in placements
        {
            let found = police_places(source, &path, placement)?;
            spots.extend(found.into_iter().map(|spot| return (region, spot)));
        }
    }
    let stations = REGIONS.into_iter().flat_map(|region| {
        let here = spots.iter().filter(|(of, _)| return *of == region).map(|(_, spot)| return *spot);
        return central_first(stations(here));
    });
    return named("police cars", stations.map(|place| return ("vigilante", Some(place))));
}

/// The parking places for the police in one file of placements.
fn police_places<S: FileSource>(
    source: &S,
    path: &str,
    placement: EntryRange,
) -> Result<Vec<Point>, CodecError>
{
    let cut_off = || return CodecError::new(format!("a list of placements in `{path}` is cut off"));
    if placement.length < u64::try_from(HEADER_BYTES).unwrap_or(0)
    {
        return Err(cut_off());
    }
    let header = source.read_range(path, placement.offset, HEADER_BYTES)?;
    let count = |offset: usize| return read_u32(&header, offset).unwrap_or(0);
    // How long an entry of the unused kinds is, nobody knows.
    if count(0) != VERSION || UNUSED_COUNTS.into_iter().any(|offset| return count(offset) != 0)
    {
        return Ok(Vec::new());
    }
    let start = u64::from(count(OBJECT_COUNT))
        .saturating_mul(OBJECT_BYTES)
        .saturating_add(u64::try_from(HEADER_BYTES).unwrap_or(0));
    let length = usize::try_from(count(PARKING_COUNT)).map_err(|_| return cut_off())?.saturating_mul(PARKING_BYTES);
    let end = start.saturating_add(u64::try_from(length).unwrap_or(u64::MAX));
    if end > placement.length
    {
        return Err(cut_off());
    }
    let listed = source.read_range(path, placement.offset.saturating_add(start), length)?;
    return Ok(listed.chunks_exact(PARKING_BYTES).filter_map(police_place).collect());
}

/// The place, when it is for the police.
fn police_place(parking: &[u8]) -> Option<Point>
{
    let is_for_police = read_u32(parking, PARKING_FLAGS)? & FOR_POLICE != 0;
    let [x, y] = [read_u32(parking, 0)?, read_u32(parking, 4)?].map(|bits| return f64::from(f32::from_bits(bits)));
    return (is_for_police && x.is_finite() && y.is_finite()).then_some([x, y]);
}

fn distance([x, y]: &Point, [other_x, other_y]: &Point) -> f64
{
    return (x - other_x).hypot(y - other_y);
}

fn middle(places: &[Point]) -> Point
{
    let count = places.iter().map(|_| return 1.0).sum::<f64>().max(1.0);
    let sum = |axis: fn(&Point) -> f64| return places.iter().map(axis).sum::<f64>();
    return [sum(|[x, _]| return *x) / count, sum(|[_, y]| return *y) / count];
}

/// One place for each station: the parking place closest to the middle of its
/// own. The middle itself may be inside the building.
fn stations(spots: impl Iterator<Item = Point>) -> Vec<Point>
{
    let mut stations: Vec<Vec<Point>> = Vec::new();
    for spot in spots
    {
        let (near, mut far): (Vec<_>, Vec<_>) = stations
            .into_iter()
            .partition(|station| return station.iter().any(|other| return distance(other, &spot) < SAME_STATION));
        far.push(near.into_iter().flatten().chain([spot]).collect());
        stations = far;
    }
    return stations
        .into_iter()
        .filter(|station| return station.len() >= PLACES_OF_A_STATION)
        .filter_map(|station| return central_first(station).first().copied())
        .collect();
}

fn central_first(mut places: Vec<Point>) -> Vec<Point>
{
    let middle = middle(&places);
    places.sort_by(|one, other| return distance(one, &middle).total_cmp(&distance(other, &middle)));
    return places;
}
