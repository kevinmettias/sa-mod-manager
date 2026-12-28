//! Checks against an install, run only where `SA_MOD_MANAGER_REAL_GTA_SA_ROOT`
//! names one. The install is only read.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::{ReadFile, STUNT_JUMP, marker_positions};
use crate::MAIN_ARCHIVE;
use crate::positions::{burglary_house_positions, vehicle_job_positions};

/// The jobs with the number of places the game has for each. Taxis are marked by
/// ten business districts, the others at buildings that players know the vehicle
/// from: eight hospitals, three fire stations, one police station, six railway
/// stations and one gas station.
const PLACES: [(&str, usize); 6] = [
    ("firefighter", 3),
    ("freight-train", 6),
    ("paramedic", 8),
    ("pimping", 1),
    ("taxi-driver", 10),
    ("vigilante", 1),
];

#[test]
fn a_real_install_gives_the_landings_and_the_vehicles_of_the_jobs()
{
    let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_SA_ROOT").map(PathBuf::from) else
    {
        eprintln!("real_data gta-sa positions: skipped (SA_MOD_MANAGER_REAL_GTA_SA_ROOT is not set)");
        return;
    };
    let read: ReadFile<'_> = &|path| return std::fs::read(root.join(path)).ok();
    let read_archive = |offset: u64, length: usize| {
        let mut archive = File::open(root.join(MAIN_ARCHIVE)).ok()?;
        archive.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = vec![0; length];
        archive.read_exact(&mut bytes).ok()?;
        return Some(bytes);
    };

    let jumps = marker_positions(STUNT_JUMP, read).expect("the stunt jumps");
    let landings = jumps.ends.iter().flatten().count();
    eprintln!("stunt jumps: {}, {landings} with a landing", jumps.positions.len());
    assert_eq!((jumps.positions.len(), jumps.ends.len(), landings), (70, 70, 69));

    let jobs = vehicle_job_positions(read, &read_archive).expect("the vehicles of the jobs");
    let mut places: BTreeMap<&str, Vec<[f64; 2]>> = BTreeMap::new();
    for (job, place) in jobs.ids.iter().zip(&jobs.positions)
    {
        places.entry(job).or_default().push(*place);
    }
    for (job, places) in &places
    {
        let shown: Vec<String> = places.iter().map(|[x, y]| return format!("{x:.0} {y:.0}")).collect();
        eprintln!("{job}: {} at {}", places.len(), shown.join(", "));
    }
    let counts: Vec<(&str, usize)> = places.iter().map(|(job, places)| return (*job, places.len())).collect();
    assert_eq!(counts, PLACES);
    // One van in each city, and the garages of San Fierro and Las Venturas beside it.
    let vans = marker_positions("gta-sa.burglary-positions", read).expect("the vans of burglary");
    let ways: Vec<f64> = vans
        .positions
        .iter()
        .zip(vans.ends.iter().flatten())
        .map(|([x, y], [end_x, end_y])| return (end_x - x).hypot(end_y - y).round())
        .collect();
    eprintln!("burglary: garages {ways:?} units from the vans");
    assert!(matches!(ways.as_slice(), [400.0..600.0, 0.0..30.0, 0.0..30.0]), "{ways:?}");
    let houses = burglary_house_positions(read, &read_archive).expect("the houses").positions;
    let within = |west: f64, south: f64, east: f64, north: f64| {
        return houses.iter().filter(|[x, y]| return (west..east).contains(x) && (south..north).contains(y)).count();
    };
    let cities = [within(44.0, -2892.0, 3000.0, -768.0), within(-3000.0, -743.0, -1270.0, 2500.0), within(685.0, 476.0, 3000.0, 3000.0)];
    eprintln!("burglary: {} houses, by city {cities:?}", houses.len());
    assert!(houses.len() > 500 && cities.iter().all(|houses| return *houses > 50), "{cities:?}");
}
