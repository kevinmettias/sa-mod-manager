//! Where the vehicles of the jobs are found, read from a made-up install.

use super::{ReadFile, SCRIPT_FILE, at, call, float, floats, global, label, short};
use crate::CodecError;
use crate::positions::{vehicle_job_positions, vehicle_job_sources};

const AMBULANCE: i16 = 416;
const FIRE_TRUCK: i16 = 407;
const FIRE_LADDER: i16 = 544;
const POLICE_CAR: i16 = 598;
const BROADWAY: i16 = 575;
const SECTOR: usize = 2048;

pub(super) fn placed_at(x: f32, y: f32) -> Vec<u8>
{
    return floats(&[x, y, 12.0, 90.0]);
}

/// The model and the numbers up to the global that keeps the generator.
fn details(model: i16) -> Vec<u8>
{
    return [short(model), [-1, -1, 0, 0, 0, 0, 10_000].map(short).concat()].concat();
}

pub(super) fn generator(place: Vec<u8>, model: i16, handle: u16) -> Vec<u8>
{
    return call(0x014B, &[place, details(model), global(handle)]);
}

pub(super) fn switch(handle: Vec<u8>, amount: i16) -> Vec<u8>
{
    return call(0x014C, &[handle, short(amount)]);
}

/// `count` globals from `first` on, the element chosen by another global.
fn array(first: u16, count: u8) -> Vec<u8>
{
    let addresses = [first.strict_mul(4).to_le_bytes(), 400u16.to_le_bytes()].concat();
    return [&[7], addresses.as_slice(), &[count, 0x80]].concat();
}

fn script() -> Vec<u8>
{
    let population = |zone: &str, kind: i16| return call(0x0767, &[label(zone), short(kind)]);
    return [
        // In the part that opens last, although the script names it first.
        generator(placed_at(1000.0, 2000.0), AMBULANCE, 20),
        generator(placed_at(1000.0, -2000.0), AMBULANCE, 21),
        generator(placed_at(1050.0, -2010.0), AMBULANCE, 22),
        switch(global(20), 101),
        switch(global(21), 101),
        switch(global(22), 101),
        // One that never works, one that stops later, one with a single car and
        // one in an array that is switched off.
        generator(placed_at(1.0, 1.0), FIRE_TRUCK, 30),
        generator(placed_at(2.0, 2.0), FIRE_TRUCK, 31),
        generator(placed_at(3.0, 3.0), FIRE_TRUCK, 32),
        generator(placed_at(4.0, 4.0), FIRE_TRUCK, 34),
        switch(global(31), 101),
        switch(global(31), 0),
        switch(global(32), 1),
        switch(global(34), 101),
        switch(array(33, 2), 0),
        // The array ends before this one.
        call(0x09E2, &[placed_at(600.0, -900.0), details(FIRE_TRUCK), label("PLATE"), global(35)]),
        switch(global(35), 101),
        generator(placed_at(700.0, -900.0), FIRE_LADDER, 36),
        switch(global(36), 101),
        [(40, 1200.5), (41, -2600.0), (42, 12.0)].map(|(number, value)| return call(0x0005, &[global(number), float(value)])).concat(),
        generator([global(40), global(41), global(42), float(0.0)].concat(), BROADWAY, 43),
        switch(global(43), 101),
        population("DOWNA", 0),
        population("DOWNB", 0),
        population("MALL", 9),
        population("NORTH", 0),
        population("OFFICE", 0),
    ]
    .concat();
}

/// The last generators of a file: place, model, flags, chance of locked doors.
type Generators<'a> = &'a [([f32; 3], i32, i32, i32)];

fn placements(generators: Generators<'_>) -> Vec<u8>
{
    let count = u32::try_from(generators.len()).expect("a few");
    let mut bytes = b"bnry".to_vec();
    bytes.resize(20, 0);
    bytes.extend(count.to_le_bytes());
    bytes.resize(60, 0);
    // Something else stands between the header and the generators.
    bytes.extend(100u32.to_le_bytes());
    bytes.resize(100, 7);
    for (point, model, flags, locked) in generators
    {
        bytes.extend(point.iter().flat_map(|number| return number.to_le_bytes()));
        bytes.extend(0f32.to_le_bytes());
        bytes.extend([*model, -1, -1, *flags, 0, *locked, 0, 0].iter().flat_map(|number| return number.to_le_bytes()));
    }
    return bytes;
}

/// An archive with each file in a sector of its own.
pub(super) fn archive(files: &[(&str, Vec<u8>)]) -> Vec<u8>
{
    let mut bytes = [b"VER2".as_slice(), &u32::try_from(files.len()).expect("a few").to_le_bytes()].concat();
    for ((name, _), sector) in files.iter().zip(1u32..)
    {
        let start = bytes.len();
        bytes.extend([sector.to_le_bytes(), 1u32.to_le_bytes()].concat());
        bytes.extend(name.bytes());
        bytes.resize(start.strict_add(32), 0);
    }
    for ((_, file), sector) in files.iter().zip(1usize..)
    {
        bytes.resize(sector.strict_mul(SECTOR), 0);
        bytes.extend(file);
    }
    bytes.resize(files.len().strict_add(1).strict_mul(SECTOR), 0);
    return bytes;
}

fn cars() -> Vec<u8>
{
    let police = i32::from(POLICE_CAR);
    return archive(&[
        ("model.dff", placements(&[([5.0, 5.0, 5.0], police, 0, 0)])),
        (
            "VEGAS_STREAM8.IPL",
            placements(&[
                // A garage under the station, the yard beside it, and a car that is
                // never locked in another street.
                ([2000.0, 1900.0, -8.0], police, 0, 25),
                ([2010.0, 1910.0, 10.0], police, 0, 25),
                ([2500.0, 1900.0, 10.0], police, 0, 0),
                // A lorry of the army inside the base.
                ([100.0, 200.0, 5.0], 433, 2, 0),
                ([900.0, 900.0, 5.0], -1, 0, 0),
            ]),
        ),
        // The story puts this one away.
        ("barriers1.ipl", placements(&[([7.0, 7.0, 7.0], police, 2, 0)])),
        ("text_stream0.ipl", b"inst\n1, 2, 3\nend\n".to_vec()),
        ("sf_stream4.ipl", placements(&[([-2100.0, 200.0, 20.0], i32::from(AMBULANCE), 1, 0)])),
    ]);
}

/// A program with the outlines of the two parts of the map that open later.
fn program() -> Vec<u8>
{
    let west = [[0.0, -3000.0], [-10.0, -1000.0], [-20.0, 400.0], [-30.0, 500.0], [-3000.0, 1600.0], [-3000.0, -3000.0]];
    let north = [[3000.0, 700.0], [900.0, 700.0], [-800.0, 700.0], [-2000.0, 2500.0], [-3000.0, 3000.0], [3000.0, 3000.0]];
    let corners = |outline: [[f32; 2]; 6]| {
        return outline.iter().flat_map(|[x, y]| return [*x, *y, 0.0]).flat_map(f32::to_le_bytes).collect::<Vec<u8>>();
    };
    return [vec![0x90; 16], corners(west), vec![1; 4], corners(north)].concat();
}

fn install(path: &str) -> Option<Vec<u8>>
{
    return Some(match path
    {
        SCRIPT_FILE => script(),
        "gta_sa.exe" => program(),
        "data/gta.dat" => b"IPL DATA\\MAPS\\A.IPL\r\n".to_vec(),
        "DATA/MAPS/A.IPL" => b"cars\r\n-2500.0, -1500.0, 30.0, 0.0, 416, -1, -1, 2, 0, 0, 0, 0\r\nend\r\n\
cull\r\n100.0, 200.0, -1.0, 0, 30.0, -1.0, 50.0, 0, 70.0, 4096, 0\r\nend\r\n"
            .to_vec(),
        "data/info.zon" => b"zone\r\nOFFICE, 0, 0, -2500, 0, 300, -2400, 200, 1, OFF\r\nNORTH, 0, 1000, 1000, 0, 2000, 2000, 200, 1, NTH\r\n\
DOWNa, 0, 1000, -1500, 0, 1100, -1400, 200, 1, DWN\r\nDOWNb, 0, 1100, -1500, 0, 1500, -1300, 200, 1, DWN\r\nMALL, 0, 0, 0, 0, 9, 9, 9, 1, MAL\r\nend\r\n"
            .to_vec(),
        "data/paths/tracks.dat" => b"4\r\n2200.0 1500.0 9.8 1\r\n2700.0 1100.0 9.8 0\r\n1400.5 -2200.0 12.5 1\r\n-2200.0 -700.0 24.0 2\r\n".to_vec(),
        _ => return None,
    });
}

fn found(read: ReadFile<'_>, archive: &[u8]) -> Result<Vec<(String, [f64; 2])>, CodecError>
{
    let answer = vehicle_job_positions(read, &|offset, length| return part(archive, offset, length))?;
    assert_eq!(answer.ends, Vec::<Option<[f64; 2]>>::new());
    return Ok(answer.ids.into_iter().zip(answer.positions).collect());
}

fn part(archive: &[u8], offset: u64, length: usize) -> Option<Vec<u8>>
{
    let start = usize::try_from(offset).ok()?;
    return archive.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
}

#[test]
fn every_job_starts_where_its_vehicle_stands_from_the_start()
{
    let expected = [
        // The middle of the larger box of the largest district.
        at("taxi-driver", 1300.0, -1400.0),
        at("taxi-driver", 150.0, -2450.0),
        at("taxi-driver", 1500.0, 1500.0),
        // Two in one yard are one place; what the later parts hold comes later.
        at("paramedic", 1000.0, -2000.0),
        at("paramedic", -2500.0, -1500.0),
        at("paramedic", -2100.0, 200.0),
        at("paramedic", 1000.0, 2000.0),
        at("firefighter", 600.0, -900.0),
        at("vigilante", 2500.0, 1900.0),
        at("vigilante", 2010.0, 1910.0),
        at("freight-train", 1400.5, -2200.0),
        at("freight-train", -2200.0, -700.0),
        at("freight-train", 2200.0, 1500.0),
        at("pimping", 1200.5, -2600.0),
    ];
    assert_eq!(found(&install, &cars()).expect("places"), expected);
}

#[test]
fn a_program_without_the_closed_parts_only_loses_their_order()
{
    let read = |path: &str| return install(path).filter(|_| return path != "gta_sa.exe");
    let places = found(&read, &cars()).expect("places");
    assert_eq!(places.len(), 14);
    let ambulance = places.iter().find(|(job, _)| return job == "paramedic");
    assert_eq!(ambulance, Some(&at("paramedic", 1000.0, 2000.0)), "as the script lists them");
}

#[test]
fn a_job_shows_no_more_than_twelve_places()
{
    let stations: String = (0..20i32).map(|number| return format!("{}.0 -900.0 5.0 1\n", number.strict_mul(100))).collect();
    let read = |path: &str| {
        return if path == "data/paths/tracks.dat" { Some(stations.clone().into_bytes()) } else { install(path) };
    };
    let places = found(&read, &cars()).expect("places");
    assert_eq!(places.iter().filter(|(job, _)| return job == "freight-train").count(), 12);
}

#[test]
fn the_sources_hold_the_parked_cars_and_not_the_archive()
{
    let archive = cars();
    let sources = vehicle_job_sources(&install, &|offset, length| return part(&archive, offset, length)).expect("sources");
    assert_eq!(
        sources.files,
        [SCRIPT_FILE, "data/info.zon", "data/paths/tracks.dat", "gta_sa.exe", "data/gta.dat", "DATA/MAPS/A.IPL"]
    );
    assert_eq!(sources.archived.len(), 48 * 6, "five in one file, one in the other");
}

#[test]
fn a_file_that_is_missing_or_cut_short_is_a_reason()
{
    let refusal = |missing: &'static str, archive: &[u8]| {
        let read = |path: &str| return install(path).filter(|_| return path != missing);
        return found(&read, archive).expect_err("refused").to_string();
    };
    assert!(refusal(SCRIPT_FILE, &cars()).contains("no readable `data/script/main.scm`"));
    assert!(refusal("data/paths/tracks.dat", &cars()).contains("no readable `data/paths/tracks.dat`"));
    assert!(refusal("", b"VER1").contains("has no header"));
    let mut file = placements(&[]);
    file.splice(20..24, 900u32.to_le_bytes());
    let cut = archive(&[("a_stream0.ipl", file)]);
    assert!(refusal("", &cut).contains("the parked cars of `a_stream0.ipl` in the archive are cut short"));
}
