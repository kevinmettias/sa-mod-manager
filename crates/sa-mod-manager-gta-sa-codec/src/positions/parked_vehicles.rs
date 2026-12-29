//! What is parked somewhere and worth the way: everything that flies or swims, bikes, and
//! the cars that never drive around in the traffic.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Parked vehicles".

use super::archived_placements::{PARKED_CARS, archived_records};
use super::entrances::distance;
use super::level::placement_sources;
use super::parked_cars::{COMMANDS, ParkedCar, placed, scripted};
use super::script::Script;
use super::{ArchivedSources, MarkerPositions, ReadFile, SCRIPT_FILE, Spot, listed_spots, required};
use crate::CodecError;
use crate::archive::ReadArchive;
use crate::text_file::{TEXT_FILE, TextFile};
use std::collections::{BTreeMap, BTreeSet};

/// The codec that answers with these places.
pub const PARKED_VEHICLE_CODEC: &str = "gta-sa.parked-vehicle-positions";

/// Every vehicle: number, model, textures, what it is, handling, the key of its name.
const VEHICLE_FILE: &str = "data/vehicles.ide";
/// The models that drive around, a row for each kind of people.
const TRAFFIC_FILE: &str = "data/cargrp.dat";
/// The same vehicle again within so many units stands in the same yard.
const TOGETHER: f64 = 60.0;

struct Vehicle
{
    kind: &'static str,
    name: String,
}

/// What the places come from.
///
/// # Errors
///
/// When the archive or the game's list of map files is missing.
pub fn parked_vehicle_sources(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<ArchivedSources, CodecError>
{
    let mut files = [SCRIPT_FILE, VEHICLE_FILE, TRAFFIC_FILE, TEXT_FILE].map(str::to_string).to_vec();
    files.extend(placement_sources(read)?);
    return Ok(ArchivedSources { files, archived: archived_records(read_archive, &PARKED_CARS)? });
}

/// Every such vehicle under its kind: `aircraft`, `boat`, `bike` and `rare-car`.
///
/// # Errors
///
/// When a file is missing, or nothing of the kind is parked anywhere.
pub fn parked_vehicle_positions(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<MarkerPositions, CodecError>
{
    let vehicles = vehicles(read)?;
    let script = Script::read(required(read, SCRIPT_FILE)?);
    let calls = script.calls(&COMMANDS);
    let mut yards: Vec<(ParkedCar, usize)> = Vec::new();
    for car in [scripted(&script, &calls), placed(read, read_archive)?].concat()
    {
        if !vehicles.contains_key(&car.model)
        {
            continue;
        }
        match yards.iter_mut().find(|(other, _)| return other.model == car.model && distance(other.point, car.point) < TOGETHER)
        {
            Some((_, count)) => *count = count.saturating_add(1),
            None => yards.push((car, 1)),
        }
    }
    let spots: Vec<Spot> = yards.iter().filter_map(|(car, count)| return Some(spot(car, *count, vehicles.get(&car.model)?))).collect();
    if spots.is_empty()
    {
        return Err(CodecError::new(format!("codec `{PARKED_VEHICLE_CODEC}` finds no such vehicle in `{SCRIPT_FILE}` and the map files")));
    }
    return Ok(listed_spots(spots));
}

fn spot(car: &ParkedCar, count: usize, vehicle: &Vehicle) -> Spot
{
    let several = (count > 1).then(|| return format!("{count} of them"));
    let locked = (car.locked_chance > 0).then(|| return format!("Locked {} times in 100", car.locked_chance));
    let note: Vec<String> = several.into_iter().chain(locked).collect();
    return Spot {
        name: Some(vehicle.name.clone()),
        note: (!note.is_empty()).then(|| return note.join(". ")),
        ..Spot::new(vehicle.kind, car.point)
    };
}

/// The vehicles that are worth the way, by their numbers.
fn vehicles(read: ReadFile<'_>) -> Result<BTreeMap<i32, Vehicle>, CodecError>
{
    let texts = required(read, TEXT_FILE)?;
    let texts = TextFile::read(&texts)?;
    let traffic = required(read, TRAFFIC_FILE)?;
    let traffic = String::from_utf8_lossy(&traffic).to_ascii_lowercase();
    let rows = traffic.lines().map(|line| return line.split('#').next().unwrap_or(line));
    let drives_around: BTreeSet<&str> = rows.flat_map(|row| return row.split(',')).map(str::trim).collect();
    let list = required(read, VEHICLE_FILE)?;
    let list = String::from_utf8_lossy(&list);
    let vehicle = |line: &str| {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        let [number, model, _, class, _, key, ..] = cells.as_slice() else
        {
            return None;
        };
        let kind = match class.to_ascii_lowercase().as_str()
        {
            "plane" | "heli" => "aircraft",
            "boat" => "boat",
            "bike" | "bmx" | "quad" => "bike",
            "car" | "mtruck" if !drives_around.contains(model.to_ascii_lowercase().as_str()) => "rare-car",
            _ => return None,
        };
        return Some((number.parse().ok()?, Vehicle { kind, name: texts.text(key).unwrap_or_else(|| return (*model).to_string()) }));
    };
    return Ok(list.lines().filter_map(vehicle).collect());
}
