//! What no checklist has, read from a made-up install: things to do, doors and the
//! pickups that come back.

use super::vehicle_jobs::archive;
use super::{SCRIPT_FILE, byte, call, float, floats, global, label, marker_positions, position_sources, short};
use crate::archive::{INTERIOR_ARCHIVE, MAIN_ARCHIVE};
use crate::positions::{
    ENTRANCE_CODEC, MarkerPositions, PICKUP_CODEC, SERVICE_CODEC, STREAMED_SCRIPTS, activity_positions, activity_sources,
    parked_vehicle_positions, parked_vehicle_sources,
};
use crate::text_file::made_up::text_file;

const HOOP: i32 = 947;
const POOL_TABLE: i32 = 2964;
const DUALITY: i32 = 2779;
const URANUS: i32 = 2872;

/// Every door: entrance, exit, interior, flags, name, hours.
const DOORS: &str = "enex\r\n\
100, 200, 10, 0, 2, 2, 8, 101, 200, 10, 90, 0, 4, \"BAR2\", 0, 2, 0, 24\r\n\
-300, 400, 10, 0, 2, 2, 8, -301, 400, 10, 90, 0, 4, \"BAR2\", 0, 2, 0, 24\r\n\
501, -70, 1001, 0, 2, 2, 8, 501, -72, 1001, 90, 11, 0, \"BAR2\", 0, 2, 0, 24\r\n\
500, 500, 10, 0, 2, 2, 8, 501, 500, 10, 90, 0, 4, \"SHOP\", 0, 2, 8, 22\r\n\
20, 30, 1003, 0, 2, 2, 8, 21, 30, 1003, 90, 6, 0, \"SHOP\", 0, 2, 0, 24\r\n\
600, 600, 10, 0, 2, 2, 8, 601, 600, 10, 90, 0, 4, \"DINER1\", 0, 2, 0, 24\r\n\
700, 700, 10, 0, 2, 2, 8, 701, 700, 10, 90, 0, 4100, \"HOUSE1\", 0, 2, 20, 6\r\n\
40, 50, 1003, 0, 2, 2, 8, 41, 50, 1003, 90, 6, 0, \"DINER1\", 0, 2, 0, 24\r\n\
60, 70, 1003, 0, 2, 2, 8, 61, 70, 1003, 90, 9, 0, \"HOUSE1\", 0, 2, 0, 24\r\n\
800, 800, 10, 0, 2, 2, 8, 810, 800, 310, 90, 0, 0, \"\", 0, 2, 0, 24\r\n\
900, 900, 10, 0, 2, 2, 8, 903, 900, 10, 90, 0, 70, \"TOWER\", 0, 2, 0, 24\r\n\
905, 905, 210, 0, 2, 2, 8, 906, 905, 210, 90, 0, 66, \"TOWER\", 0, 2, 0, 24\r\n\
-900, 900, 50, 0, 2, 2, 8, -500, 900, 8, 90, 17, 0, \"HALL\", 0, 2, 0, 24\r\n\
-501, 901, 8, 0, 2, 2, 8, -900, 902, 50, 90, 0, 0, \"HALLOUT\", 0, 2, 0, 24\r\n\
1000, 1000, 0, 0, 0, 0, 8, 1100, 1000, 0, 90, 0, 0, \"\", 0, 2, 0, 24\r\n\
700, 1970, 916, 0, 2, 2, 8, 690, 1960, 3, 90, 0, 4, \"BACKDOOR\", 0, 2, 0, 24\r\n\
end\r\n";

/// A model with a negative number has its name in a list at the start.
fn script() -> Vec<u8>
{
    let named = |name: &str| return call(0x03A4, &[label(name)]);
    let pickup = |model: Vec<u8>, kind: i8, place: [f32; 3]| return call(0x0213, &[model, byte(kind), floats(&place), global(90)]);
    let near = |x: f32, y: f32| return call(0x00EC, &[global(3), floats(&[x, y, 10.0, 10.0]), byte(0)]);
    let names: Vec<u8> = ["", "BRIBE", "BODYARMOUR"].iter().flat_map(|name| {
        let mut entry = name.as_bytes().to_vec();
        entry.resize(24, 0);
        return entry;
    }).collect();
    return [
        // A jump over the globals, of which there are none, and one over the names.
        [vec![2, 0, 1], 7_i32.to_le_bytes().to_vec()].concat(),
        [vec![2, 0, 1], 0_i32.to_le_bytes().to_vec(), vec![0], 3_u32.to_le_bytes().to_vec(), names].concat(),
        named("INITIAL"),
        call(0x032B, &[short(355), byte(15), byte(60), floats(&[10.0, 20.0, 11.0]), global(91)]),
        pickup(short(371), 15, [30.0, 40.0, 250.4]),
        pickup(byte(-1), 15, [50.0, 60.0, 9.0]),
        pickup(byte(-2), 15, [22.0, 33.0, 1003.0]),
        // One for a single time, and one of a model that is no pickup.
        pickup(short(355), 3, [1.0, 1.0, 1.0]),
        pickup(short(999), 15, [1.0, 1.0, 1.0]),
        // The dock crane.
        call(0x029B, &[byte(-2), floats(&[-1500.0, 120.0, 26.0]), global(70)]),
        call(0x029B, &[byte(-2), floats(&[-1.0, 1.0, 26.0]), global(71)]),
        named("GUNS1"),
        pickup(short(355), 15, [2.0, 2.0, 2.0]),
        named("COLLS"),
        call(0x032B, &[short(342), byte(15), byte(20), floats(&[70.0, 80.0, 11.0]), global(92)]),
        named("CRANES"),
        near(-2080.0, 256.0),
        call(0x0471, &[global(3), global(70), floats(&[50.0, 50.0]), byte(0)]),
        call(0x016C, &[floats(&[2027.0, -1420.0, 16.0, 137.0]), byte(0)]),
        call(0x016D, &[floats(&[1550.0, -1675.0, 14.0, 90.0]), byte(0)]),
        named("ADPLANE"),
        call(0x0A40, &[floats(&[1685.0, -2238.0, 14.0]), byte(14), global(95)]),
    ]
    .concat();
}

fn files(path: &str) -> Option<Vec<u8>>
{
    let text = match path
    {
        SCRIPT_FILE => return Some(script()),
        STREAMED_SCRIPTS =>
        {
            let meeting = call(0x00EC, &[global(3), floats(&[1812.0, -1929.0, 100.0, 100.0]), byte(0)]);
            return Some([call(0x03A4, &[label("LOWRCON")]), meeting.clone(), call(0x0005, &[global(1), float(1.0)]), meeting].concat());
        }
        "text/american.gxt" =>
        {
            return Some(text_file(&[("BAR2", "Bar"), ("SHOP", "24-7"), ("DINER1", "Diner"), ("HOUSE1", "House"), ("HALL", "Generator Hall"), ("DODO", "Dodo"), ("BUS", "Bus")]));
        }
        "data/paths/tracks.dat" => "2\r\n1700 -1950 14 1\r\n1800 -1950 14 0\r\n",
        "data/gta.dat" => "IDE DATA\\MAPS\\A.IDE\r\nIPL DATA\\MAPS\\A.IPL\r\nIPL DATA\\MAPS\\B.IPL\r\n",
        "DATA/MAPS/A.IDE" =>
        {
            "objs\r\n947, bskballhub_lax01, x, 100, 0\r\n2964, K_POOLTABLESM, x, 100, 0\r\n2779, cj_coin_op_2, x, 100, 0\r\n2872, CJ_COIN_OP_3, x, 100, 0\r\nend\r\n"
        }
        "DATA/MAPS/A.IPL" => DOORS,
        "data/vehicles.ide" => "cars\r\n# number, model\r\n593, dodo, dodo, plane, DODO, DODO, null\r\n509, bike, bike, bmx, BIKE, NONAME, null\r\n\
            431, bus, bus, car, BUS, BUS, null\r\n445, admiral, admiral, car, ADMIRAL, ADMIRAL, null\r\nend\r\n",
        "data/cargrp.dat" => "admiral, sadler # Workers\r\n# bus\r\n",
        "DATA/MAPS/B.IPL" => "grge\r\n10, 20, 3, 20, 20, 10, 40, 9, 1, 5, spray\r\n0, 0, 3, 2, 0, 0, 2, 9, 1, 33, police\r\n0, 0, 3, 2, 0, 0, 2, 9, 1, 1, story\r\nend\r\n\
            cars\r\n400, 500, 20, 0, 593, 1, 1, 0, 0, 0, 0, 0\r\n410, 500, 20, 0, 593, 1, 1, 0, 0, 0, 0, 0\r\n900, 500, 20, 0, 593, 1, 1, 0, 0, 60, 0, 0\r\n\
            5, 6, 7, 0, 445, 1, 1, 0, 0, 0, 0, 0\r\n7, 8, 9, 0, 431, 1, 1, 0, 0, 0, 0, 0\r\n8, 9, 9, 0, 509, 1, 1, 0, 0, 0, 0, 0\r\nend\r\ninst\r\n947, bskballhub_lax01, 0, 1000, -1000, 13, 0, 0, 0, 1, -1\r\n2779, cj_coin_op_2, 6, 25, 33, 1003, 0, 0, 0, 1, -1\r\nend\r\n",
        _ => return None,
    };
    return Some(text.as_bytes().to_vec());
}

fn placed(objects: &[([f32; 3], i32, i32)]) -> Vec<u8>
{
    let mut bytes = b"bnry".to_vec();
    bytes.extend(u32::try_from(objects.len()).expect("a few").to_le_bytes());
    bytes.resize(28, 0);
    bytes.extend(76_u32.to_le_bytes());
    bytes.resize(76, 0);
    for (place, model, interior) in objects
    {
        bytes.extend(place.iter().chain(&[0.0, 0.0, 0.0, 1.0]).flat_map(|number| return number.to_le_bytes()));
        bytes.extend([*model, *interior, -1].iter().flat_map(|number| return number.to_le_bytes()));
    }
    return bytes;
}

fn archives(name: &str, offset: u64, length: usize) -> Option<Vec<u8>>
{
    let bytes = match name
    {
        MAIN_ARCHIVE => archive(&[("lae_stream0.ipl", placed(&[([1015.0, -1010.0, 13.0], HOOP, 0), ([1500.0, -1010.0, 13.0], HOOP, 0x0400 + 13)]))]),
        INTERIOR_ARCHIVE => archive(&[(
            "int_la_stream0.ipl",
            placed(&[
                ([505.0, -75.0, 1000.0], POOL_TABLE, 11),
                ([506.0, -78.0, 1000.0], POOL_TABLE, 0x0100 + 11),
                ([24.0, 31.0, 1003.0], URANUS, 6),
                // A room without a door: the only one of its interior is far away.
                ([400.0, 400.0, 1003.0], DUALITY, 6),
            ]),
        )]),
        _ => return None,
    };
    let start = usize::try_from(offset).ok()?;
    return bytes.get(start..start.checked_add(length)?).map(<[u8]>::to_vec);
}

/// Every place of a kind with its name and note.
fn of_kind(found: &MarkerPositions, kind: &str) -> Vec<([f64; 2], String)>
{
    let text = |texts: &[Option<String>], at: usize| return texts.get(at).cloned().flatten().unwrap_or_else(|| return "-".to_string());
    return found
        .positions
        .iter()
        .zip(&found.ids)
        .enumerate()
        .filter(|(_, (_, id))| return *id == kind)
        .map(|(at, (place, _))| return (*place, format!("{}: {}", text(&found.names, at), text(&found.notes, at))))
        .collect();
}

fn at(x: f64, y: f64, told: &str) -> ([f64; 2], String)
{
    return ([x, y], told.to_string());
}

#[test]
fn a_thing_in_an_interior_is_at_every_door_that_leads_there()
{
    let found = activity_positions(&files, &archives).expect("things to do");
    assert_eq!(of_kind(&found, "pool-table"), [at(100.0, 200.0, "Bar: 2 pool tables"), at(-300.0, 400.0, "Bar: 2 pool tables")]);
    assert_eq!(
        of_kind(&found, "arcade-machine"),
        [at(500.0, 500.0, "24-7: Duality, They Crawled From Uranus. Open 8:00 to 22:00")],
        "the machine without a door in reach is nowhere"
    );
}

#[test]
fn things_outside_that_stand_together_are_one_place()
{
    let found = activity_positions(&files, &archives).expect("things to do");
    assert_eq!(of_kind(&found, "basketball-court"), [at(1000.0, -1000.0, "-: 2 hoops"), at(1500.0, -1010.0, "-: 1 hoop")]);
}

#[test]
fn what_only_the_script_knows_is_found_by_its_commands()
{
    let found = activity_positions(&files, &archives).expect("things to do");
    let places = |kind: &str| return of_kind(&found, kind).into_iter().map(|(place, _)| return place).collect::<Vec<_>>();
    assert_eq!(places("lowrider-meet"), [[1812.0, -1929.0]], "the script asks for the same place again");
    assert_eq!(places("crane"), [[-2080.0, 256.0], [-1500.0, 120.0]]);
    assert_eq!(places("flight"), [[1685.0, -2238.0]]);
    assert_eq!(places("train-station"), [[1700.0, -1950.0]]);
}

#[test]
fn what_moves_in_an_interior_changes_what_the_places_come_from()
{
    let sources = activity_sources(&files, &archives).expect("the sources");
    assert!(sources.files.iter().any(|file| return file == "DATA/MAPS/B.IPL"));
    let moved = |name: &str, offset: u64, length: usize| {
        let mut bytes = archives(name, offset, length)?;
        // The records of the one file start here.
        if name == INTERIOR_ARCHIVE && length == 160
        {
            *bytes.first_mut()? ^= 0x40;
        }
        return Some(bytes);
    };
    assert_ne!(activity_sources(&files, &moved).expect("the sources").archived, sources.archived);
}

#[test]
fn a_missing_archive_of_the_interiors_is_told_by_name()
{
    let without = |name: &str, offset: u64, length: usize| return (name == MAIN_ARCHIVE).then(|| return archives(name, offset, length))?;
    let reason = activity_positions(&files, &without).expect_err("no archive").to_string();
    assert!(reason.contains(INTERIOR_ARCHIVE), "{reason}");
}

#[test]
fn every_door_outside_says_what_it_leads_into_and_when()
{
    let found = marker_positions(ENTRANCE_CODEC, &files).expect("the doors");
    assert_eq!(
        of_kind(&found, "building"),
        [
            at(100.0, 200.0, "Bar: -"),
            at(-300.0, 400.0, "Bar: -"),
            at(500.0, 500.0, "24-7: Open 8:00 to 22:00"),
            at(600.0, 600.0, "Diner: Open on a date only"),
            // The way into an interior that has no other door, and not the way out,
            // which is under the ground.
            at(-900.0, 900.0, "Generator Hall: -"),
        ]
    );
    assert_eq!(of_kind(&found, "house"), [at(700.0, 700.0, "House: Open to burglars, 20:00 to 6:00")]);
    let sources = position_sources(ENTRANCE_CODEC, &files).expect("the files");
    assert_eq!(sources, ["data/gta.dat", "DATA/MAPS/A.IPL", "DATA/MAPS/B.IPL", "text/american.gxt"]);
}

#[test]
fn a_garage_is_known_by_its_use_and_the_script_says_where_the_player_wakes_up()
{
    let found = marker_positions(SERVICE_CODEC, &files).expect("the services");
    let places = |kind: &str| return of_kind(&found, kind).into_iter().map(|(place, _)| return place).collect::<Vec<_>>();
    assert_eq!(places("spray-shop"), [[15.0, 30.0]]);
    assert_eq!(places("impound"), [[1.0, 1.0]]);
    assert_eq!(places("hospital"), [[2027.0, -1420.0]]);
    assert_eq!(places("police-station"), [[1550.0, -1675.0]]);
    assert_eq!(found.positions.len(), 4, "a garage of the story is nothing to the player");
    assert!(position_sources(SERVICE_CODEC, &files).expect("the files").contains(&SCRIPT_FILE.to_string()));
}

#[test]
fn a_vehicle_that_drives_around_anyway_is_not_worth_the_way()
{
    let main = |offset: u64, length: usize| return archives(MAIN_ARCHIVE, offset, length);
    let found = parked_vehicle_positions(&files, &main).expect("parked vehicles");
    assert_eq!(of_kind(&found, "aircraft"), [at(400.0, 500.0, "Dodo: 2 of them"), at(900.0, 500.0, "Dodo: Locked 60 times in 100")]);
    assert_eq!(of_kind(&found, "rare-car"), [at(7.0, 8.0, "Bus: -")]);
    assert_eq!(of_kind(&found, "bike"), [at(8.0, 9.0, "bike: -")], "one without a name in the text file has that of its model");
    assert_eq!(found.positions.len(), 4);
    assert!(parked_vehicle_sources(&files, &main).expect("the sources").files.contains(&"data/cargrp.dat".to_string()));
}

#[test]
fn a_lift_says_where_it_comes_out()
{
    let found = marker_positions(ENTRANCE_CODEC, &files).expect("the doors");
    assert_eq!(
        of_kind(&found, "passage"),
        [
            at(800.0, 800.0, "Way up: Comes out 300 m further up"),
            at(900.0, 900.0, "Way up: Comes out 200 m further up"),
            at(905.0, 905.0, "Way down: Comes out 200 m further down"),
        ]
    );
    let ends: Vec<[f64; 2]> = found.ends.iter().flatten().copied().collect();
    assert_eq!(ends, [[810.0, 800.0], [906.0, 905.0], [903.0, 900.0]]);
}

#[test]
fn a_pickup_that_comes_back_has_its_name_and_one_of_a_mission_is_left_out()
{
    let found = marker_positions(PICKUP_CODEC, &files).expect("the pickups");
    assert_eq!(
        of_kind(&found, "weapon"),
        [at(10.0, 20.0, "AK-47: 60 rounds"), at(70.0, 80.0, "Grenades: 20 rounds. A reward for a complete collection")]
    );
    assert_eq!(of_kind(&found, "parachute"), [at(30.0, 40.0, "Parachute: 250 m above the sea")]);
    assert_eq!(of_kind(&found, "bribe"), [at(50.0, 60.0, "Police bribe: -")]);
    assert_eq!(of_kind(&found, "armour"), [at(500.0, 500.0, "Body armour: Inside the building")]);
    assert_eq!(found.positions.len(), 5);
}
