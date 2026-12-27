//! Parked police cars from made-up map archives.

use super::police_cars::{police_car_sources, police_cars};
use super::ItemPlaces;
use super::script_places::Point;
use crate::CodecError;
use crate::test_files::{MemoryFiles, image_archive};

const ARCHIVES: &str = "common/data/images.txt";
/// What a parking place says when nothing is special about it, and the police.
const ALWAYS: u32 = 0x660;
const POLICE: u32 = 0x4;

/// A file of placements: some objects, then the parking places.
fn placements(objects: u32, parking: &[([f32; 2], u32)]) -> Vec<u8>
{
    let count = u32::try_from(parking.len()).expect("a few places");
    let mut header = [0u32; 17];
    header[..5].copy_from_slice(&[3, objects, 0, 0, count]);
    let mut bytes: Vec<u8> = header.map(u32::to_le_bytes).concat();
    bytes.extend(vec![0xEE; objects as usize * 48]);
    for ([x, y], flags) in parking
    {
        let mut entry = [0u8; 56];
        entry[..4].copy_from_slice(&x.to_le_bytes());
        entry[4..8].copy_from_slice(&y.to_le_bytes());
        entry[44..48].copy_from_slice(&flags.to_le_bytes());
        bytes.extend(entry);
    }
    return bytes;
}

/// A station with places in a row, the first at `x`.
fn station(x: f32, y: f32, places: u8) -> Vec<([f32; 2], u32)>
{
    return (0..places).map(|place| return ([x + 5.0 * f32::from(place), y], ALWAYS | POLICE)).collect();
}

fn archive(entries: &[(&str, Vec<u8>)]) -> Vec<u8>
{
    return image_archive(entries, false);
}

fn places(files: &MemoryFiles) -> Result<Vec<Point>, CodecError>
{
    let ItemPlaces::Named(places) = police_cars(files)? else
    {
        panic!("the places have the id of the work");
    };
    assert!(places.iter().all(|(id, _)| return id == "vigilante"), "{places:?}");
    return Ok(places.into_iter().map(|(_, place)| return place).collect());
}

fn listing(archives: &[&str]) -> Vec<u8>
{
    let lines = archives.iter().map(|archive| return format!("platformimg:/data/maps/{archive}\t0\r\n"));
    return lines.collect::<String>().into_bytes();
}

#[test]
fn the_first_islands_come_first_and_the_middle_of_each_before_its_ends()
{
    let ordinary = ([500.0, 0.0], ALWAYS);
    let east = [station(100.0, 0.0, 3), station(400.0, 0.0, 3), vec![ordinary]].concat();
    let files = MemoryFiles::default()
        .with(ARCHIVES, listing(&["jersey/far", "generic/procobj", "east/near", "east/gone"]))
        .with("pc/data/maps/jersey/far.img", archive(&[("far_stream0.wpl", placements(0, &station(-900.0, 0.0, 4)))]))
        .with(
            "pc/data/maps/east/near.img",
            archive(&[
                ("near_stream0.wpl", placements(2, &east)),
                ("near_stream1.wpl", placements(0, &[])),
                // The third station lies in two files.
                ("near_stream2.wpl", placements(1, &station(1000.0, 0.0, 2))),
                ("near_stream3.wpl", placements(0, &station(1010.0, 0.0, 1))),
            ]),
        );

    let found = places(&files);

    assert_eq!(found, Ok(vec![[405.0, 0.0], [105.0, 0.0], [1005.0, 0.0], [-895.0, 0.0]]));
}

#[test]
fn one_or_two_parking_places_make_no_station()
{
    let files = MemoryFiles::default().with(ARCHIVES, listing(&["east/near"])).with(
        "pc/data/maps/east/near.img",
        archive(&[("near_stream0.wpl", placements(0, &station(100.0, 0.0, 2)))]),
    );

    let error = police_cars(&files).expect_err("nowhere a car stands for sure");

    assert_eq!(error.to_string(), "the game's files name no place for police cars");
}

#[test]
fn a_cut_off_list_is_refused_and_a_kind_nobody_knows_is_passed_over()
{
    let of = |bytes: Vec<u8>| {
        return MemoryFiles::default()
            .with(ARCHIVES, listing(&["east/near"]))
            .with("pc/data/maps/east/near.img", archive(&[("near_stream0.wpl", bytes)]));
    };
    let whole = placements(1, &station(100.0, 0.0, 3));
    let mut unknown = whole.clone();
    *unknown.get_mut(8).expect("the count of another kind") = 1;
    let mut cut_off = whole.clone();
    cut_off.truncate(whole.len().saturating_sub(8));

    assert_eq!(places(&of(whole)), Ok(vec![[105.0, 0.0]]));
    let error = police_cars(&of(cut_off)).expect_err("the last place is not whole");
    assert_eq!(error.to_string(), "a list of placements in `pc/data/maps/east/near.img` is cut off");
    assert!(police_cars(&of(unknown)).is_err());
}

#[test]
fn another_archive_in_the_same_place_is_noticed()
{
    let with = |places: u8| {
        return MemoryFiles::default().with(ARCHIVES, listing(&["east/near"])).with(
            "pc/data/maps/east/near.img",
            archive(&[("near_stream0.wpl", placements(0, &station(0.0, 0.0, places)))]),
        );
    };

    let telling = [3, 3, 200].map(|places| return police_car_sources(&with(places)).expect("the archive is there"));

    assert_eq!(telling[0], telling[1]);
    assert_ne!(telling[0], telling[2]);
}
