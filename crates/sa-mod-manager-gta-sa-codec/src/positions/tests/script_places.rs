//! Places the mission script gives, read from made-up scripts.

use super::{
    ReadFile, SCRIPT_FILE, STREAMED_SCRIPTS, at, byte, call, float, floats, global, label, named,
    refusal, short,
};

const LOS_SANTOS: &str = "gta-sa.los-santos-mission-positions";
const PLAYER: u16 = 3;

pub(super) fn script_name(name: &str) -> Vec<u8>
{
    return call(0x03A4, &[label(name)]);
}

/// Whether the player stands on foot at a point.
fn marker(point: &[Vec<u8>]) -> Vec<u8>
{
    return call(0x00FF, &[global(PLAYER), point.concat(), floats(&[1.2, 1.2, 2.0]), byte(0)]);
}

fn marker_at(x: f32, y: f32) -> Vec<u8>
{
    return marker(&[float(x), float(y), float(12.0)]);
}

fn title(key: &str) -> Vec<u8>
{
    return call(0x00BA, &[label(key), short(1000), byte(2)]);
}

fn set_float(number: u16, value: f32) -> Vec<u8>
{
    return call(0x0005, &[global(number), float(value)]);
}

pub(super) fn main_script(parts: &[Vec<u8>]) -> impl Fn(&str) -> Option<Vec<u8>> + use<>
{
    let bytes = parts.concat();
    return move |path| return (path == SCRIPT_FILE).then(|| return bytes.clone());
}

fn missions(read: ReadFile<'_>) -> Vec<(String, [f64; 2])>
{
    return named(LOS_SANTOS, read);
}

#[test]
fn a_mission_starts_at_the_last_marker_before_its_title()
{
    let read = main_script(&[
        script_name("INT"),
        marker(&[global(459), global(460), global(461)]),
        title("INTRO_1"),
        marker_at(30.0, 40.0),
        // Commands that say nothing about a place.
        vec![0x01, 0x00, 4, 0, 0x50, 0x00, 1, 7, 0, 0, 0],
        title("INTRO_2"),
        script_name("SWEET"),
        marker_at(-5.0, 6.0),
        title("SWEET_1"),
        title("SWEET1B"),
        script_name("STRAP"),
        marker_at(70.0, 71.0),
        title("STRAP_4"),
        marker_at(80.0, 81.0),
        title("STRAP_4"),
        script_name("MISSION"),
        set_float(459, 10.0),
        set_float(460, -20.0),
        set_float(461, 12.0),
    ]);
    assert_eq!(
        missions(&read),
        vec![
            at("big-smoke", 10.0, -20.0),
            at("ryder", 30.0, 40.0),
            at("tagging-up-turf", -5.0, 6.0),
            at("cleaning-the-hood", -5.0, 6.0),
            at("house-party", 70.0, 71.0),
        ]
    );
}

#[test]
fn a_mission_whose_marker_is_not_certain_has_no_place()
{
    let moving = [set_float(459, 10.0), set_float(460, 20.0), set_float(461, 1.0)].concat();
    let start = [
        script_name("INT"),
        marker(&[global(459), global(460), global(461)]),
        title("INTRO_1"),
        marker_at(3.0, 4.0),
        title("INTRO_2"),
    ]
    .concat();
    let ryder = vec![at("ryder", 3.0, 4.0)];
    assert_eq!(missions(&main_script(std::slice::from_ref(&start))), ryder, "the globals are never set");
    let read = main_script(&[start.clone(), moving.clone(), set_float(460, 21.0)]);
    assert_eq!(missions(&read), ryder, "one global is set to two numbers");
    let read = main_script(&[start, moving.clone(), moving]);
    assert_eq!(missions(&read), vec![at("big-smoke", 10.0, 20.0), at("ryder", 3.0, 4.0)]);
    let read = main_script(&[marker_at(1.0, 2.0), script_name("INT"), title("INTRO_1")]);
    let error = refusal(LOS_SANTOS, &read);
    assert!(error.contains("finds none of its places in `data/script/main.scm`"), "{error}");
}

#[test]
fn medals_are_at_their_school_and_the_triathlon_at_its_first_start()
{
    let read = main_script(&[
        script_name("PSCH"),
        marker_at(1.0, 2.0),
        title("DESERT5"),
        script_name("BSCHOO"),
        marker_at(3.0, 4.0),
        script_name("TRI"),
        marker_at(5.0, 6.0),
        marker_at(7.0, 8.0),
        title("BOTTY"),
    ]);
    assert_eq!(
        named("gta-sa.school-medal-positions", &read),
        vec![at("pilot-school", 1.0, 2.0), at("boat-school", 3.0, 4.0)]
    );
    assert_eq!(named("gta-sa.triathlon-positions", &read), vec![at("beat-the-cock", 5.0, 6.0)]);
}

#[test]
fn assets_start_at_markers_for_a_vehicle_or_a_player_on_foot()
{
    let in_vehicle = |model| return call(0x00DD, &[global(PLAYER), short(model)]);
    // The script asks whether the player is not there: the condition is negated.
    let not_at = |x, y| {
        let point = [float(x), float(y), float(1.0)].concat();
        return call(0x80FE, &[global(PLAYER), point, floats(&[3.0; 3]), byte(0)]);
    };
    let main = [
        script_name("ODDVEH"),
        in_vehicle(481),
        not_at(1.0, 2.0),
        in_vehicle(463),
        not_at(3.0, 4.0),
        in_vehicle(481),
        title("COUR1"),
        script_name("QUARRYS"),
        marker_at(7.0, 8.0),
        title("QUARRY"),
    ]
    .concat();
    let streamed = [vec![0; 5], script_name("VALET"), not_at(0.0, 9.0), marker_at(5.0, 6.0)].concat();
    let read = |path: &str| {
        return match path
        {
            SCRIPT_FILE => Some(main.clone()),
            STREAMED_SCRIPTS => Some(streamed.clone()),
            _ => None,
        };
    };
    assert_eq!(
        named("gta-sa.asset-positions", &read),
        vec![
            at("quarry", 7.0, 8.0),
            at("valet-parking", 5.0, 6.0),
            at("courier-los-santos", 1.0, 2.0),
            at("courier-san-fierro", 3.0, 4.0),
        ]
    );
}

#[test]
fn a_race_starts_at_the_tournament_that_offers_it_or_in_its_own_mission()
{
    let note = |number| return call(0x04AE, &[global(50), byte(number)]);
    let offer = |number, first, last| {
        let set = |local: u8, value| return call(0x0006, &[vec![3, local, 0], byte(value)]);
        return [call(0x0038, &[global(50), byte(number)]), set(1, first), set(2, last)].concat();
    };
    let read = main_script(&[
        script_name("CESAR"),
        marker_at(1.0, 1.0),
        title("CESAR_1"),
        script_name("TRACE"),
        marker_at(2.0, 2.0),
        title("TRACE_1"),
        note(0),
        marker_at(3.0, 3.0),
        title("TRACE_1"),
        note(1),
        script_name("CPRACE"),
        call(0x0038, &[global(51), byte(1)]),
        offer(0, 0, 1),
        offer(1, 25, 26),
    ]);
    assert_eq!(
        named("gta-sa.race-positions", &read),
        vec![
            at("high-stakes-low-rider", 1.0, 1.0),
            at("little-loop", 2.0, 2.0),
            at("8-track", 3.0, 3.0),
            at("dirt-track", 3.0, 3.0),
        ]
    );
}

#[test]
fn a_property_is_at_the_sale_pickup_its_global_keeps()
{
    let place = [100, 101, 102].map(global).concat();
    let read = main_script(&[
        call(0x0518, &[place, global(9), label("PROP_3"), global(1688)]),
        call(0x0517, &[floats(&[5.0, 6.0, 7.0]), label("PROP_4"), global(1685)]),
        call(0x0517, &[floats(&[5.0, 6.0, 7.0]), label("PROP_4"), global(1684)]),
        call(0x0517, &[floats(&[5.0, 6.0, 7.0]), label("PROP_4"), global(1717)]),
        [set_float(100, 1.0), set_float(101, 2.0), set_float(102, 3.0)].concat(),
    ]);
    assert_eq!(
        named("gta-sa.property-positions", &read),
        vec![at("santa-maria-beach", 1.0, 2.0), at("wang-cars-showroom", 5.0, 6.0)]
    );
}

#[test]
fn the_export_lists_are_at_the_first_object_away_from_the_origin()
{
    let object = |x, y, z| {
        return call(0x029B, &[byte(-45), floats(&[x, y, z]), vec![3, 27, 0]]);
    };
    let read = main_script(&[
        object(9.0, 9.0, 9.0),
        script_name("IMPEXPM"),
        object(0.0, 0.0, 0.0),
        object(-15.0, 13.0, 2.0),
        object(1.0, 1.0, 1.0),
    ]);
    let expected = ["list-1", "list-2", "list-3"].map(|id| return at(id, -15.0, 13.0));
    assert_eq!(named("gta-sa.export-list-positions", &read), expected);
}

/// A jump table that stands at `start` in the file, with its cases after it.
/// Each case sets a place: `x` is `first_x` and the number of the case.
fn jump_table(start: usize, cases: u8, first_x: f32) -> Vec<u8>
{
    const ENTRIES: u8 = 7;
    let long = |value: i32| return [&[1], value.to_le_bytes().as_slice()].concat();
    let set = |local: u8, value| return call(0x0007, &[vec![3, local, 0], float(value)]);
    let bodies: Vec<Vec<u8>> = (0..cases)
        .map(|case| return [set(10, first_x + f32::from(case)), set(11, 50.0), set(12, 1.0)].concat())
        .collect();
    let table = |addresses: &[i32]| {
        let pairs = (0..ENTRIES).map(|entry| {
            let address = addresses.get(usize::from(entry));
            let value = address.map_or(-1, |_| return i32::from(entry));
            return [long(value), long(address.copied().unwrap_or(0))].concat();
        });
        let head = [global(389), long(i32::from(cases)), long(0), long(0)].concat();
        return call(0x0871, &[head, pairs.flatten().collect()]);
    };
    let mut end = start.strict_add(table(&[]).len());
    let mut addresses = Vec::new();
    for body in &bodies
    {
        addresses.push(i32::try_from(end).expect("a small script"));
        end = end.strict_add(body.len());
    }
    return [table(&addresses), bodies.concat()].concat();
}

#[test]
fn girlfriends_are_at_the_homes_of_the_jump_table_with_a_case_for_each()
{
    let codec = "gta-sa.girlfriend-positions";
    let name = script_name("GFAGNT");
    let dates = jump_table(name.len(), 4, 100.0);
    let homes = jump_table(name.len().strict_add(dates.len()), 6, 0.0);
    let error = refusal(codec, &main_script(&[name.clone(), dates.clone()]));
    assert!(error.contains("finds none of its places"), "{error}");
    assert_eq!(
        named(codec, &main_script(&[name, dates, homes])),
        vec![
            at("girlfriend-denise", 0.0, 50.0),
            at("girlfriend-michelle", 1.0, 50.0),
            at("girlfriend-helena", 2.0, 50.0),
            at("girlfriend-barbara", 3.0, 50.0),
            at("girlfriend-katie", 4.0, 50.0),
            at("girlfriend-millie", 5.0, 50.0),
        ]
    );
}
