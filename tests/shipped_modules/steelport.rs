//! Where things are in the city of Saints Row: The Third, asked of the shipped module
//! over an install with zones made up for it.

use crate::install::{Install, shipped_codec};
use crate::remastered_map::pack_archive;

/// CRC-32 in lower case, from 0 and without a last inversion, as the game names things.
fn hash(name: &str) -> [u8; 4]
{
    let hash = name.bytes().fold(0_u32, |hash, letter| {
        return (0..8).fold(hash ^ u32::from(letter.to_ascii_lowercase()), |hash, _| {
            return if hash & 1 == 1 { (hash >> 1) ^ 0xEDB8_8320 } else { hash >> 1 };
        });
    });
    return hash.to_le_bytes();
}

fn floats(numbers: &[f32]) -> Vec<u8>
{
    return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
}

fn text(text: &str) -> Vec<u8>
{
    return text.bytes().chain([0]).collect();
}

fn long(number: usize) -> [u8; 4]
{
    return u32::try_from(number).expect("a small file").to_le_bytes();
}

fn short(number: usize) -> [u8; 2]
{
    return u16::try_from(number).expect("a small file").to_le_bytes();
}

struct Object
{
    handle: u64,
    parent: u64,
    kind: &'static str,
    properties: Vec<(&'static str, Vec<u8>)>,
}

/// A zone file with these objects.
fn zone(objects: &[Object]) -> Vec<u8>
{
    let mut body = [b"FBOW".as_slice(), &long(5), &long(objects.len()), &long(objects.len())].concat();
    body.resize(0x30, 0);
    body.extend(objects.iter().flat_map(|object| return object.handle.to_le_bytes()));
    for object in objects
    {
        body.resize(body.len().next_multiple_of(16), 0);
        let mut properties: Vec<u8> = Vec::new();
        for (name, value) in &object.properties
        {
            properties.resize(properties.len().next_multiple_of(4), 0);
            properties.extend([[1, 0], short(value.len())].concat());
            properties.extend(hash(name));
            properties.extend(value);
        }
        body.extend([object.handle.to_le_bytes(), object.parent.to_le_bytes()].concat());
        body.extend(hash(object.kind));
        body.extend([short(object.properties.len()), short(properties.len()), [0, 0], [0, 0]].concat());
        body.extend(properties);
    }
    let mut zone = [long(0x2234), long(body.len())].concat();
    zone.resize(0x20, 0);
    zone.extend(body);
    return zone;
}

/// A string table with one bucket.
fn texts(texts: &[(&str, &str)]) -> Vec<u8>
{
    let wide = |number: usize| return u64::try_from(number).expect("a small file").to_le_bytes();
    let strings_at = 0x1C_usize.saturating_add(texts.len().saturating_mul(8));
    let mut table = [0xA84C_7F73_u32.to_le_bytes(), [1, 0, 1, 0], long(texts.len())].concat();
    table.extend([wide(texts.len()), wide(0x1C)].concat());
    let mut strings: Vec<u8> = Vec::new();
    for (id, text) in texts
    {
        table.extend(wide(strings_at.saturating_add(strings.len())));
        strings.extend(hash(id));
        strings.extend(text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    }
    table.extend(strings);
    return table;
}

const PLACE: &str = "object_smart_transform";

/// A city of one district, one hood and one block, which is had by a store.
fn city() -> Vec<u8>
{
    let square = floats(&[10.0, 10.0, 50.0, 10.0, 50.0, 40.0, 10.0, 40.0]);
    let nowhere = floats(&[0.0; 3]);
    return zone(&[
        Object { handle: 0x1_0000_0001, parent: 0, kind: "district", properties: vec![(PLACE, floats(&[1.0; 3])), ("district_display_tag", text("ONE"))] },
        Object { handle: 0x1_0000_0002, parent: 0x1_0000_0001, kind: "hood", properties: vec![(PLACE, nowhere.clone()), ("hood_display_tag", text("HOOD_DT_02"))] },
        Object {
            handle: 0x1_0000_0003,
            parent: 0x1_0000_0002,
            kind: "city_takeover_region",
            properties: vec![(PLACE, nowhere), ("city_takeover_points", square), ("city_takeover_gameplay", 0x1_0000_0004_u64.to_le_bytes().to_vec())],
        },
        Object { handle: 0x1_0000_0004, parent: 0, kind: "shop_object", properties: vec![(PLACE, floats(&[12.5, 3.0, 14.5]))] },
        Object { handle: 0x1_0000_0005, parent: 0, kind: "photo_op", properties: vec![(PLACE, floats(&[-7.0, 3.0, 8.0]))] },
        Object {
            handle: 0x1_0000_0006,
            parent: 0,
            kind: "navpoint",
            properties: vec![(PLACE, floats(&[21.0, 3.0, 22.0])), ("ctg_object_name", text("chop01_target3_spawn"))],
        },
    ]);
}

fn install(name: &str, zone: &[u8]) -> Install
{
    let install = Install::new(name);
    let container = pack_archive(&[("streets.czn_pc", zone)], true);
    install.write("cache/sr3_city_0.vpp_pc", &pack_archive(&[("streets.str2_pc", &container)], false));
    let hood_texts = texts(&[("ONE", "DOWNTOWN"), ("HOOD_DT_02", "SUNSET PARK")]);
    install.write("cache/misc.vpp_pc", &pack_archive(&[("hud_us.le_strings", &hood_texts)], false));
    return install;
}

#[test]
fn the_places_of_the_city_go_by_the_numbers_of_the_save()
{
    let install = install("steelport-places", &city());
    let places = shipped_codec("saints-row-3-saves.city-places").of(&install).marker_positions().expect("the zones are read").expect("places");
    let places: Vec<(Option<&str>, [f64; 2])> = places.iter().map(|place| return (place.id.as_deref(), place.world)).collect();
    assert_eq!(places, [(Some("2"), [30.0, 25.0]), (Some("3"), [12.5, 14.5]), (Some("5"), [-7.0, 8.0])], "a hood, a block at its store, a find");
}

#[test]
fn what_the_phone_lists_is_at_its_point_or_in_the_middle_of_its_hood()
{
    let install = install("steelport-phone", &city());
    let places = shipped_codec("saints-row-3-saves.phone-places").of(&install).marker_positions().expect("the zones are read").expect("places");
    let places: Vec<(Option<&str>, [f64; 2])> = places.iter().map(|place| return (place.id.as_deref(), place.world)).collect();
    assert_eq!(places, [(Some("status-quo"), [21.0, 22.0]), (Some("vortex"), [30.0, 25.0]), (Some("2-luther"), [30.0, 25.0])]);
}

#[test]
fn the_hoods_have_the_names_of_the_game_and_the_blocks_the_numbers_of_the_save()
{
    let install = install("steelport-areas", &city());
    let areas = |codec: &str| {
        let areas = shipped_codec(codec).of(&install).areas().expect("the zones are read").expect("areas");
        return areas.into_iter().map(|area| return (area.name, area.region.unwrap_or_default(), area.outline.len())).collect::<Vec<_>>();
    };
    let named = |name: &str| return (name.to_string(), "Downtown".to_string(), 4);
    assert_eq!(areas("saints-row-3-saves.areas"), [named("Sunset Park")]);
    assert_eq!(areas("saints-row-3-saves.outlines"), [named("2"), named("3"), named("4")]);
}

#[test]
fn a_zone_that_cannot_be_read_and_a_game_without_the_city_are_told()
{
    let whole = city();
    let cut = install("steelport-cut", whole.get(..whole.len().saturating_sub(9)).expect("a part of it"));
    let reason = |install: &Install| {
        return shipped_codec("saints-row-3-saves.city-places").of(install).marker_positions().expect_err("refused").to_string();
    };
    assert!(reason(&cut).contains("streets.czn_pc"), "{}", reason(&cut));
    let empty = Install::new("steelport-empty");
    assert!(reason(&empty).contains("sr3_city_0.vpp_pc"), "{}", reason(&empty));
}
