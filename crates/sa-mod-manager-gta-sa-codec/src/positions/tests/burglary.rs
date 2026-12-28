//! Where burglary begins and which houses it can be done in, read from a made-up
//! install.

use super::vehicle_jobs::{archive, generator, placed_at, switch};
use super::{SCRIPT_FILE, call, global, label};
use crate::positions::{burglary_house_positions, burglary_house_sources, marker_positions, position_sources};

const CODEC: &str = "gta-sa.burglary-positions";
const VAN: i16 = 609;
const HOUSE: i32 = 3600;
const HOUSE_WITH_ANOTHER_NAME: i32 = 3601;

fn script() -> Vec<u8>
{
    let named = |name: &str| return call(0x03A4, &[label(name)]);
    return [
        named("MAIN"),
        generator(placed_at(2200.0, -1700.0), VAN, 20),
        generator(placed_at(-2100.0, 0.0), VAN, 21),
        generator(placed_at(9.0, 9.0), VAN, 22),
        generator(placed_at(8.0, 8.0), VAN, 23),
        [20, 21, 22, 23].map(|van| return switch(global(van), 101)).concat(),
        // It is away as long as this mission runs.
        named("GUNS1"),
        switch(global(20), 0),
        switch(global(20), 101),
        // This one does not come back, and that one only in another mission.
        named("WASTED"),
        switch(global(22), 101),
        switch(global(22), 0),
        switch(global(23), 0),
        named("LATER"),
        switch(global(23), 101),
    ]
    .concat();
}

fn install(path: &str) -> Option<Vec<u8>>
{
    let text = match path
    {
        SCRIPT_FILE => return Some(script()),
        "data/gta.dat" => "IDE DATA\\MAPS\\A.IDE\r\nIPL DATA\\MAPS\\A.IPL\r\n",
        "DATA/MAPS/A.IDE" => "objs\r\n3600, CompFukHouse2, walls, 299, 0\r\n3601, shop, walls, 299, 0\r\nend\r\n",
        "DATA/MAPS/A.IPL" =>
        {
            "grge\r\n2700, -2000, 12, 2710, -2000, 2700, -1980, 17, 1, 1, burg_lk\r\n\
             -2120, 0, 34, -2110, 0, -2120, 10, 40, 1, 1, brgSFSE\r\n2190, -1700, 12, 2210, -1700, 2190, -1690, 17, 1, 2, other\r\nend\r\n\
             enex\r\n30, 40, 5, 0, 2, 2, 8, 31, 41, 5, 0, 0, 4100, \"SFHSS1\", 0, 2, 20, 6\r\n\
             50, 60, 5, 0, 2, 2, 8, 51, 61, 5, 0, 0, 4, \"BAR1\", 0, 2, 0, 24\r\n\
             70, 80, 5, 0, 2, 2, 8, 71, 81, 5, 0, 5, 4096, \"SFHSS1\", 0, 2, 0, 24\r\nend\r\n"
        }
        _ => return None,
    };
    return Some(text.as_bytes().to_vec());
}

/// A placement file with objects: place, model and interior.
fn objects(placed: &[([f32; 2], i32, i32)]) -> Vec<u8>
{
    let mut bytes = b"bnry".to_vec();
    bytes.extend(u32::try_from(placed.len()).expect("a few").to_le_bytes());
    bytes.resize(28, 0);
    bytes.extend(76u32.to_le_bytes());
    bytes.resize(76, 0);
    for ([x, y], model, interior) in placed
    {
        bytes.extend([*x, *y, 12.0, 0.0, 0.0, 0.0, 1.0].iter().flat_map(|number| return number.to_le_bytes()));
        bytes.extend([*model, *interior, -1].iter().flat_map(|number| return number.to_le_bytes()));
    }
    return bytes;
}

fn houses() -> Vec<u8>
{
    return archive(&[
        (
            "lae_stream0.ipl",
            objects(&[
                ([1.0, 2.0], HOUSE, 0),
                ([3.0, 4.0], HOUSE_WITH_ANOTHER_NAME, 0),
                // Inside of a building, and one that is part of every interior.
                ([5.0, 6.0], HOUSE, 5),
                ([7.0, 8.0], HOUSE, 0x0400 + 13),
            ]),
        ),
        // The story puts this one there.
        ("truthsfarm.ipl", objects(&[([9.0, 9.0], HOUSE, 0)])),
    ]);
}

fn read_houses(offset: u64, length: usize) -> Option<Vec<u8>>
{
    let start = usize::try_from(offset).ok()?;
    return houses().get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
}

#[test]
fn burglary_begins_at_the_vans_that_stay_and_ends_at_the_garage_nearest_to_each()
{
    let found = marker_positions(CODEC, &install).expect("the vans");
    assert_eq!(found.positions, [[2200.0, -1700.0], [-2100.0, 0.0]]);
    assert_eq!(found.ids, ["burglar", "burglar"]);
    assert_eq!(found.ends, [Some([2705.0, -1990.0]), Some([-2115.0, 5.0])], "the garage beside the first is another one");
    assert_eq!(position_sources(CODEC, &install).expect("the files"), [SCRIPT_FILE, "data/gta.dat", "DATA/MAPS/A.IPL"]);
}

#[test]
fn a_script_without_the_vans_is_an_error_that_names_the_file()
{
    let read = |path: &str| return if path == SCRIPT_FILE { Some(generator(placed_at(1.0, 1.0), 416, 20)) } else { install(path) };
    let reason = marker_positions(CODEC, &read).expect_err("no van").to_string();
    assert!(reason.contains(CODEC) && reason.contains(SCRIPT_FILE), "{reason}");
}

#[test]
fn the_houses_are_those_with_such_a_door_in_their_model_or_in_a_placement_file()
{
    let found = burglary_house_positions(&install, &read_houses).expect("the houses");
    assert_eq!(found.positions, [[1.0, 2.0], [7.0, 8.0], [30.0, 40.0]]);
    assert!(found.ids.is_empty() && found.ends.is_empty());
}

#[test]
fn a_house_that_moves_changes_what_the_houses_come_from()
{
    let sources = burglary_house_sources(&install, &read_houses).expect("the sources");
    assert_eq!(sources.files, ["data/gta.dat", "DATA/MAPS/A.IPL", "data/gta.dat", "DATA/MAPS/A.IDE"]);
    let moved = archive(&[("lae_stream0.ipl", objects(&[([1.5, 2.0], HOUSE, 0), ([7.0, 8.0], HOUSE, 13)]))]);
    let read_moved = |offset: u64, length: usize| {
        let start = usize::try_from(offset).ok()?;
        return moved.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
    };
    assert_ne!(burglary_house_sources(&install, &read_moved).expect("the sources").archived, sources.archived);
}
