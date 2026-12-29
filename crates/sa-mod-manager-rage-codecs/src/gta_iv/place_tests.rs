//! Places of missions, activities and side jobs, from made-up scripts.

use super::activities::{booty_calls, friend_activities, gay_tony_feats, minigames, triathlons};
use super::cab_jobs::cab_jobs;
use super::characters::{gay_tony_characters, girlfriends, random_characters};
use super::city_places::city_places;
use super::odd_jobs::{assassinations, base_jumps, bike_thefts, exotic_exports, gang_wars, races};
use super::script_positions::{bridges, helicopter_tours};
use super::story_missions::{gay_tony_missions, story_missions};
use super::*;
use crate::test_files::{MemoryFiles, TEST_KEY, TestScript, image_archive};

const ADD_BLIP: u32 = 0x3E7D_3074;

fn script() -> TestScript
{
    return TestScript::default();
}

/// Read places from the scripts of an edition.
fn read(
    edition: Edition,
    scripts: Vec<(&str, TestScript)>,
    reader: impl FnOnce(&Scripts<'_, MemoryFiles>) -> Result<ItemPlaces, CodecError>,
) -> Result<ItemPlaces, CodecError>
{
    let folder = match edition
    {
        Edition::Base => "",
        Edition::LostAndDamned => "TLAD/",
        Edition::BalladOfGayTony => "TBoGT/",
    };
    let entries: Vec<(&str, Vec<u8>)> =
        scripts.into_iter().map(|(name, script)| return (name, script.compiled(true))).collect();
    let files = MemoryFiles::default()
        .with(&format!("{folder}common/data/cdimages/script.img"), image_archive(&entries, true));
    let scripts = Scripts::open_with(&files, edition, ArchiveCipher::from_key(&TEST_KEY))?;
    return reader(&scripts);
}

fn named(items: &[(&str, [f64; 2])]) -> Result<ItemPlaces, CodecError>
{
    let items = items.iter().map(|(id, place)| return (id.to_string(), *place)).collect();
    return Ok(ItemPlaces::Named(items));
}

/// A blip at the point the local variable at `index` holds.
fn blip_at_local(script: TestScript, index: i16) -> TestScript
{
    return (0..3)
        .fold(script, |script, word| return script.local_word(index, word))
        .local(900)
        .native_named(ADD_BLIP, 4);
}

fn point_in_local(script: TestScript, index: i16, point: [f32; 2]) -> TestScript
{
    return script.point(point).store_point(|script| return script.local(index));
}

/// The start of `main.sco`: the functions that fill the tables, then a row for
/// each contact, mission and place on the map.
fn main_script(
    contacts: &[(i8, [f32; 2])],
    missions: &[(i8, i8, i16, &str)],
    map_places: &[(i8, [f32; 2], i16)],
) -> TestScript
{
    let map_places: Vec<_> = map_places.iter().map(|(number, point, picture)| return (*number, *point, 9, *picture)).collect();
    return main_script_with_shops(contacts, missions, &map_places);
}

/// The same with the number of the shop at each place.
fn main_script_with_shops(
    contacts: &[(i8, [f32; 2])],
    missions: &[(i8, i8, i16, &str)],
    map_places: &[(i8, [f32; 2], i8, i16)],
) -> TestScript
{
    let (code, add_contact) = script().function(7, |body| return body);
    let (code, add_mission) = code.function(9, |body| return body);
    let (code, add_map_place) = code.function(9, |body| return body);
    let code = contacts.iter().fold(code, |code, (number, point)| {
        return code.small(*number).point(*point).small(1).small(1).small(25).call(add_contact);
    });
    let code = missions.iter().fold(code, |code, (start, contact, number, name)| {
        return code
            .small(0)
            .small(1)
            .small(*start)
            .small(*contact)
            .text("NAME")
            .short(*number)
            .small(1)
            .small(1)
            .text(name)
            .call(add_mission);
    });
    return map_places.iter().fold(code, |code, (number, point, shop, picture)| {
        return code
            .small(*number)
            .point(*point)
            .small(4)
            .small(*shop)
            .short(*picture)
            .small(2)
            .small(0)
            .call(add_map_place);
    });
}

#[test]
fn a_mission_starts_at_its_contact_or_where_its_script_first_marks_the_map()
{
    let main = main_script(
        &[(1, [100.5, -20.0]), (36, [-5.0, 6.0]), (23, [7.0, 8.0]), (15, [-1.0, -1.0])],
        &[
            (0, 1, 2, "at_contact"),
            (1, 1, 4, "by_phone"),
            (0, 15, 5, "nowhere"),
            (1, 0, 91, "ending"),
            (1, 0, 60, "by_phone"),
            (0, 1, 0, "scene"),
        ],
        &[(2, [1610.5, 2350.0], 57)],
    );
    // The blip is made by a function, at a place kept in a variable that is
    // written as a sum of constants.
    let by_phone = script()
        .coordinate(-2212.5)
        .coordinate(2.0)
        .op(14, &[])
        .coordinate(2444.0)
        .coordinate(13.5)
        .store_point(|script| return script.local(527));
    let (by_phone, mark) = by_phone.function(3, |body| {
        return (0..3u8)
            .fold(body, |body, parameter| return body.op(54 + parameter, &[]).op(49, &[]))
            .local(900)
            .native_named(ADD_BLIP, 4);
    });
    let by_phone =
        (0..3).fold(by_phone, |code, word| return code.local_word(527, word)).call(mark);

    let places = read(
        Edition::Base,
        vec![("main.sco", main), ("by_phone.sco", by_phone)],
        story_missions,
    );

    // Contact 15 is a row without a place, and `nowhere.sco` does not exist.
    assert_eq!(
        places,
        named(&[
            ("mission-2", [100.5, -20.0]),
            ("mission-4", [-2210.5, 2444.0]),
            ("mission-60", [7.0, 8.0]),
            ("mission-91", [-5.0, 6.0]),
        ])
    );
}

#[test]
fn a_place_that_changes_while_the_mission_runs_is_not_taken()
{
    let main = main_script(&[], &[(1, 0, 4, "moving"), (1, 0, 5, "still")], &[]);
    let moving = point_in_local(script(), 40, [10.0, 10.0]);
    let moving = blip_at_local(point_in_local(moving, 40, [500.0, 10.0]), 40);
    // Two metres away is the same door.
    let still = point_in_local(script(), 40, [10.0, 10.0]);
    let still = blip_at_local(point_in_local(still, 40, [12.0, 10.0]), 40);

    let places = read(
        Edition::Base,
        vec![("main.sco", main), ("moving.sco", moving), ("still.sco", still)],
        story_missions,
    );

    assert_eq!(places, named(&[("mission-5", [10.0, 10.0])]));
}

#[test]
fn tony_gives_his_missions_at_the_clubs()
{
    let main = main_script(
        &[(1, [1.5, 0.0]), (2, [2.5, 0.0]), (3, [3.5, 0.0])],
        &[(1, 15, 122, "tony2"), (1, 15, 124, "tony4a"), (1, 15, 126, "tony4b"), (0, 1, 130, "tony9")],
        &[],
    );

    let places = read(Edition::BalladOfGayTony, vec![("main.sco", main)], gay_tony_missions);

    assert_eq!(
        places,
        named(&[
            ("tbogt-mission-122", [2.5, 0.0]),
            ("tbogt-mission-124", [3.5, 0.0]),
            ("tbogt-mission-126", [3.5, 0.0]),
            ("tbogt-mission-130", [1.5, 0.0]),
        ])
    );
}

#[test]
fn an_activity_is_at_the_first_place_with_its_icon()
{
    let tables = || {
        return main_script(
            &[],
            &[],
            &[(9, [90.0, 9.0], 46), (3, [30.0, 3.0], 46), (5, [50.0, 5.0], 52), (4, [40.0, 4.0], 57)],
        );
    };
    let arcade = script()
        .point([7.0, 7.5])
        .local(1)
        .native_named(0x2921_6610, 4)
        .point([8.0, 8.5])
        .local(1)
        .native_named(0x2921_6610, 4);

    let games =
        read(Edition::Base, vec![("main.sco", tables()), ("puzzle.sco", arcade)], minigames);
    let friends = read(Edition::Base, vec![("main.sco", tables())], friend_activities);

    assert_eq!(
        games,
        named(&[("pool", [30.0, 3.0]), ("darts", [50.0, 5.0]), ("qub3d", [8.0, 8.5])])
    );
    let Ok(ItemPlaces::Named(friends)) = friends else
    {
        panic!("{friends:?}");
    };
    assert!(friends.contains(&("friend-jacob-eating".to_string(), [40.0, 4.0])), "{friends:?}");
    assert!(friends.iter().all(|(id, _)| !id.ends_with("bowling")), "{friends:?}");
}

/// The clothes shops have one icon, and the numbers of the shops differ between the editions.
#[test]
fn the_places_of_the_city_have_their_kind_and_the_name_of_the_shop()
{
    let rows = [(6, [90.0, 9.0], 4, 50), (35, [10.0, 1.0], 6, 50), (36, [20.0, 2.0], 6, 50), (37, [30.0, 3.0], 5, 50), (4, [40.0, 4.0], 8, 47), (21, [1.0, 1.0], 17, 79)];
    let read_from = |rows: &[(i8, [f32; 2], i8, i16)]| {
        let scripts = vec![("main.sco", main_script_with_shops(&[], &[], rows))];
        return read(Edition::LostAndDamned, scripts, city_places);
    };
    let Ok(ItemPlaces::Told(places)) = read_from(&rows) else
    {
        panic!("{:?}", read_from(&rows));
    };
    let told: Vec<_> = places.iter().map(|told| return (told.kind, told.name.as_ref(), told.place)).collect();
    assert_eq!(told, [
        ("russian-shop", "Russian Shop", [90.0, 9.0]),
        ("modo", "Modo", [30.0, 3.0]),
        ("perseus", "Perseus", [10.0, 1.0]),
        ("perseus", "Perseus", [20.0, 2.0]),
        ("bar", "Bar", [40.0, 4.0]),
    ], "a garage is no place to go to");
    let error = read_from(&[(21, [1.0, 1.0], 17, 79)]).expect_err("nothing is left");
    assert_eq!(error.to_string(), "the game's scripts mark no place on the map");
}

#[test]
fn each_triathlon_has_its_own_start()
{
    let starts = |places: &[(i8, [f32; 2], i16)]| {
        let scripts = vec![("main.sco", main_script(&[], &[], places))];
        return read(Edition::BalladOfGayTony, scripts, triathlons);
    };

    let all = starts(&[(62, [60.0, 6.0], 65), (11, [10.0, 1.0], 65), (12, [0.0, 0.0], 46), (20, [20.0, 2.0], 65)]);
    let missing = starts(&[(11, [10.0, 1.0], 65), (20, [20.0, 2.0], 65)]).expect_err("one is missing");

    assert_eq!(
        all,
        named(&[
            ("tbogt-triathlon-boabo", [10.0, 1.0]),
            ("tbogt-triathlon-charge_island", [20.0, 2.0]),
            ("tbogt-triathlon-alderney", [60.0, 6.0]),
        ])
    );
    assert_eq!(missing.to_string(), "the map has 2 triathlons, not three");
}

/// A script that puts one of ten targets on the map.
fn targets(cases: impl IntoIterator<Item = i32>) -> TestScript
{
    let cases = cases.into_iter().map(|case| {
        let code = point_in_local(script(), 60, [0.0, 0.0]);
        return (case, point_in_local(code, 70, [case as f32 + 0.5, 20.0]));
    });
    return blip_at_local(script().local(861).op(49, &[]).switch(cases), 70);
}

#[test]
fn each_target_has_the_place_its_case_stores()
{
    let places =
        read(Edition::Base, vec![("bell3m.sco", targets((0..10).rev()))], assassinations);
    let gap = read(Edition::Base, vec![("bell3m.sco", targets(1..11))], assassinations);

    let Ok(ItemPlaces::Named(places)) = places else
    {
        panic!("{places:?}");
    };
    assert_eq!(places.len(), 9);
    assert_eq!(places.first(), Some(&("assassination-1".to_string(), [0.5, 20.0])));
    assert_eq!(places.last(), Some(&("assassination-9".to_string(), [8.5, 20.0])));
    assert!(gap.is_err(), "the cases must be the numbers from 0: {gap:?}");
}

#[test]
fn base_jumps_are_the_records_a_function_fills_by_number()
{
    let (jumps, _) = script().function(2, |body| {
        let cases = (0..15).map(|case| {
            let code = script()
                .point([case as f32, -5.5])
                .store_point(|code| return code.op(54, &[]).op(49, &[]).small(0).op(1, &[]))
                .point([900.0, 900.0])
                .store_point(|code| return code.op(54, &[]).op(49, &[]).small(12).op(1, &[]));
            return (case, code);
        });
        return body.op(55, &[]).op(49, &[]).op(49, &[]).switch(cases);
    });

    let places =
        read(Edition::BalladOfGayTony, vec![("basejumplauncher.sco", jumps)], base_jumps);

    let expected = (0..15).map(|jump| return [f64::from(jump), -5.5]).collect();
    assert_eq!(places, Ok(ItemPlaces::Listed(expected)));
}

#[test]
fn a_girlfriend_lives_where_the_list_of_homes_has_her_number()
{
    let (homes, _) = script().function(2, |body| {
        let cases = (0..5).map(|girl| {
            let home = script().point([girl as f32, 7.5]);
            return (girl, home.store_point(|code| return code.op(54, &[]).op(49, &[]).small(0).op(1, &[])));
        });
        return body.op(55, &[]).op(49, &[]).op(49, &[]).switch(cases);
    });

    let places = read(Edition::Base, vec![("dating_michelle.sco", homes)], girlfriends);

    assert_eq!(places, Ok(ItemPlaces::Listed((0..5).map(|girl| return [f64::from(girl), 7.5]).collect())));
}

#[test]
fn all_exports_share_the_one_place_that_stays_the_same()
{
    let delivery = point_in_local(script(), 681, [1720.5, 2510.0]);
    let export = blip_at_local(delivery, 681);
    // The car's place is drawn from several.
    let export = point_in_local(export, 690, [1.5, 1.5]);
    let export = blip_at_local(point_in_local(export, 690, [700.0, 1.5]), 690);

    let places = read(Edition::Base, vec![("roman10m.sco", export)], exotic_exports);

    let Ok(ItemPlaces::Named(places)) = places else
    {
        panic!("{places:?}");
    };
    let spots: Vec<_> = places.into_iter().map(|(_, place)| return place).collect();
    assert_eq!(spots, vec![[1720.5, 2510.0]; 10]);
}

fn array_of_points(code: TestScript, array: i16, points: &[[f32; 2]]) -> TestScript
{
    return (0i8..).zip(points).fold(code, |code, (index, point)| {
        return code
            .point(*point)
            .store_point(|code| return code.element(index, 3, array));
    });
}

#[test]
fn wars_are_shown_at_the_places_they_break_out_at_in_turn()
{
    let blips = |code: TestScript, array: i16| {
        return code
            .small(3)
            .local(5)
            .op(49, &[])
            .small(3)
            .local(array)
            .op(65, &[])
            .op(52, &[])
            .local(900)
            .native_named(ADD_BLIP, 4);
    };
    let code = array_of_points(script(), 390, &[[3.5, 0.0], [4.5, 0.0]]);
    let code = array_of_points(code, 380, &[[1.5, 0.0], [2.5, 0.0]]);
    let code = array_of_points(code, 100, &[[0.5, 0.5]]);
    let wars = blips(blips(code, 380), 390);

    let places = read(Edition::LostAndDamned, vec![("gangwarc.sco", wars)], gang_wars);

    let Ok(ItemPlaces::Named(places)) = places else
    {
        panic!("{places:?}");
    };
    assert_eq!(places.len(), 25);
    let first: Vec<(&str, f64)> =
        places.iter().take(5).map(|(id, [x, _])| return (id.as_str(), *x)).collect();
    assert_eq!(
        first,
        [
            ("tlad_gang_wars-00", 1.5),
            ("tlad_gang_wars-01", 2.5),
            ("tlad_gang_wars-02", 3.5),
            ("tlad_gang_wars-03", 4.5),
            ("tlad_gang_wars-04", 1.5),
        ]
    );
}

#[test]
fn races_are_the_array_with_a_start_for_each_of_them()
{
    let starts: Vec<[f32; 2]> = (0..9i16).map(|race| return [f32::from(race), 5.0]).collect();
    let code = array_of_points(script(), 500, &starts[..4]);
    let code = array_of_points(code, 701, &starts);

    let places = read(Edition::Base, vec![("brucie5m.sco", code)], races);

    let Ok(ItemPlaces::Named(places)) = places else
    {
        panic!("{places:?}");
    };
    assert_eq!(places.len(), 9);
    assert!(places.contains(&("race-airport_run".to_string(), [6.0, 5.0])), "{places:?}");
}

#[test]
fn bikes_stand_where_one_function_places_them_in_turn()
{
    let thefts = |count: i16| {
        let (code, _) = script().function(0, |body| {
            return (0..count).fold(body, |body, bike| {
                let body = point_in_local(body, 605, [f32::from(bike), 3.5]);
                return point_in_local(body, 648, [f32::from(bike), 4.5]);
            });
        });
        return read(Edition::LostAndDamned, vec![("jim3m.sco", code)], bike_thefts);
    };

    let Ok(ItemPlaces::Named(places)) = thefts(10) else
    {
        panic!("ten bikes are placed");
    };
    assert_eq!(places.first(), Some(&("tlad_bike_thefts-00".to_string(), [0.0, 3.5])));
    assert_eq!(places.last(), Some(&("tlad_bike_thefts-09".to_string(), [9.0, 3.5])));
    assert!(thefts(9).is_err());
}

#[test]
fn an_episode_lists_its_characters_with_their_scripts()
{
    // A record of 20 words in a global table: the place at word 10, the name
    // of the script at word 15.
    let record = |code: TestScript, word: i8| {
        return code
            .op(55, &[])
            .op(49, &[])
            .small(20)
            .short(30257)
            .op(64, &[])
            .op(65, &[])
            .small(word * 4)
            .op(1, &[]);
    };
    let main = || {
        return [("Arnaud1", 1.5), ("Arnaud2", 2.5), ("Margot1", 3.5)].iter().fold(
            script(),
            |code, (name, x)| {
                let code = code.point([*x, 2.0]).store_point(|code| return record(code, 10));
                return record(code.text(name), 15).op(69, &[16]);
            },
        );
    };

    let meetings = read(Edition::BalladOfGayTony, vec![("main.sco", main())], gay_tony_characters);

    let Ok(ItemPlaces::Chosen(meetings)) = meetings else
    {
        panic!("{meetings:?}");
    };
    let told: Vec<_> = meetings.iter().map(|one| return (one.id.as_str(), one.number, one.place)).collect();
    assert_eq!(
        told,
        [
            ("tbogt-character-arnaud", Some(1), [1.5, 2.0]),
            ("tbogt-character-arnaud", Some(2), [2.5, 2.0]),
            ("tbogt-character-margot", Some(1), [3.5, 2.0]),
        ]
    );
}

/// The script of Roman's jobs: a cab at two places, then a choice of where the
/// customer waits and one of where to take them.
fn cab_job(fares: i32) -> TestScript
{
    const CREATE_CAR: u32 = 0x2F1D_6843;
    let cab_at = |code: TestScript, index: i16, place: [f32; 2]| {
        let code = point_in_local(code, index, place).small(1);
        let code = (0..3).fold(code, |code, word| return code.local_word(index, word));
        return code.local(910).small(1).native_named(CREATE_CAR, 6);
    };
    let places = |index: i16, y: f32| {
        return (0..fares).map(move |fare| return (fare, point_in_local(script(), index, [fare as f32 + 0.5, y])));
    };
    let code = cab_at(cab_at(script(), 40, [-300.0, 1400.0]), 44, [810.0, -270.0]);
    let code = code.local(861).op(49, &[]).switch(places(70, 20.0));
    let code = code.local(862).op(49, &[]).switch(places(60, 30.0));
    return blip_at_local(blip_at_local(code, 70), 60);
}

#[test]
fn a_cab_job_begins_at_the_depot_and_the_save_chooses_the_customer()
{
    let jobs = read(Edition::Base, vec![("roman8m.sco", cab_job(10))], cab_jobs);

    let Ok(ItemPlaces::Chosen(jobs)) = jobs else
    {
        panic!("{jobs:?}");
    };
    assert_eq!(jobs.len(), 11);
    let depot = Choice { id: "taxi".to_string(), number: None, place: [810.0, -270.0], end: None };
    assert_eq!(jobs.first(), Some(&depot));
    let last = Choice { id: "taxi".to_string(), number: Some(9), place: [9.5, 20.0], end: Some([9.5, 30.0]) };
    assert_eq!(jobs.last(), Some(&last));
    let fewer = read(Edition::Base, vec![("roman8m.sco", cab_job(9))], cab_jobs);
    assert!(fewer.is_err(), "ten of both, or the numbers in the save mean something else: {fewer:?}");
}

#[test]
fn every_meeting_with_a_character_has_its_place()
{
    const CREATE_CHARACTER: u32 = 0x4A67_3763;
    let meeting = |x: f32| {
        let code = script().small(1).small(5).point([x, 2.0]).local(900).small(1);
        return code.native_named(CREATE_CHARACTER, 7);
    };

    let scripts = vec![("brian_1.sco", meeting(1.5)), ("brian_3.sco", meeting(3.5)), ("mel.sco", meeting(9.0))];
    let all = read(Edition::Base, scripts, random_characters);

    let choice = |id: &str, number, x| return Choice { id: id.to_string(), number: Some(number), place: [x, 2.0], end: None };
    // The second meeting has no script here; the third keeps its number.
    let expected = [choice("character-brian", 1, 1.5), choice("character-brian", 3, 3.5), choice("character-mel", 1, 9.0)];
    assert_eq!(all, Ok(ItemPlaces::Chosen(expected.to_vec())));
}

#[test]
fn a_category_without_any_place_is_refused_with_the_reason()
{
    let error = read(Edition::Base, vec![("main.sco", script())], minigames)
        .expect_err("there is nothing in the script");
    let missing = read(Edition::Base, vec![("main.sco", script())], exotic_exports)
        .expect_err("the script is not in the archive");

    assert_eq!(error.to_string(), "the game's files name no place for minigames");
    assert_eq!(
        missing.to_string(),
        "`common/data/cdimages/script.img` has no `roman10m.sco`"
    );
}

const IS_IN_BOX: u32 = 0x0437_222B;
const IS_IN_SLANTED_BOX: u32 = 0x6101_57C9;

/// Asks whether the player is in a box around a point.
fn watch(script: TestScript, middle: [f32; 2]) -> TestScript
{
    let size = |script: TestScript| return [50.0, 1.0, 9.0].into_iter().fold(script, TestScript::coordinate);
    return size(script.small(0).point(middle)).small(0).native_named(IS_IN_BOX, 8);
}

/// Sets the flag of a bridge, in an array that all scripts share.
fn flown_under(script: TestScript, bridge: i8) -> TestScript
{
    return script.small(1).global_element(bridge, 1, 4000).op(50, &[]);
}

fn bridge_places(script: TestScript) -> Result<ItemPlaces, CodecError>
{
    return read(Edition::Base, vec![("stat_bridge.sco", script)], bridges);
}

#[test]
fn a_bridge_is_between_the_boxes_that_were_watched_before_its_flag_was_set()
{
    let first = watch(watch(script(), [500.0, 500.0]), [100.0, 20.0]);
    let first = flown_under(watch(flown_under(first, 0), [100.0, 40.0]), 0);
    let slanted = first.small(0).point([10.0, 10.0]).point([30.0, 50.0]);
    let slanted = slanted.coordinate(4.0).small(0).native_named(IS_IN_SLANTED_BOX, 9);

    let places = bridge_places(flown_under(slanted, 1));

    assert_eq!(places, Ok(ItemPlaces::Listed(vec![[100.0, 30.0], [20.0, 30.0]])));
}

#[test]
fn bridges_with_a_gap_in_their_numbers_are_refused()
{
    let script = flown_under(watch(script(), [100.0, 20.0]), 0);

    let error = bridge_places(flown_under(script, 2)).expect_err("bridge 1 is missing");

    assert_eq!(error.to_string(), "`stat_bridge.sco` has no place for bridge 1");
}

#[test]
fn every_helicopter_tour_starts_where_the_helicopters_stand()
{
    let code = point_in_local(point_in_local(script(), 217, [345.0, -717.0]), 220, [366.0, -731.0]);

    let tours = read(Edition::Base, vec![("manhat_heli_tours.sco", code)], helicopter_tours);

    assert_eq!(tours, Ok(ItemPlaces::Listed(vec![[345.0, -717.0]; 5])));
}

#[test]
fn each_booty_call_is_at_the_door_its_part_of_the_script_stores()
{
    let doors = (0_i8..12).fold(script(), |code, number| {
        return point_in_local(point_in_local(code, 161, [f32::from(number) + 0.5, 7.0]), 300, [900.0, 900.0]);
    });

    let places = read(Edition::BalladOfGayTony, vec![("bootycall.sco", doors)], booty_calls);

    let Ok(ItemPlaces::Named(homes)) = places else
    {
        panic!("{places:?}");
    };
    assert_eq!(homes.len(), 10);
    assert_eq!(homes.first(), Some(&("tbogt-booty_call-jojo".to_string(), [0.5, 7.0])));
    assert_eq!(homes.last(), Some(&("tbogt-booty_call-domino".to_string(), [9.5, 7.0])));
}

#[test]
fn a_feat_is_where_its_game_is_played()
{
    let places = [(1, [10.0, 1.0], 120), (2, [20.0, 2.0], 109), (3, [30.0, 3.0], 52), (4, [40.0, 4.0], 49)];

    let club = point_in_local(point_in_local(script(), 10, [0.1, 0.04]), 20, [-430.0, 350.0]);
    let scripts = vec![("ambnightclubhc2.sco", club), ("main.sco", main_script(&[], &[], &places))];

    let feats = read(Edition::BalladOfGayTony, scripts, gay_tony_feats);

    assert_eq!(
        feats,
        named(&[
            ("tbogt-cage-championship", [10.0, 1.0]),
            ("tbogt-golf-flags", [20.0, 2.0]),
            ("tbogt-darts-180", [30.0, 3.0]),
            ("tbogt-bowling", [40.0, 4.0]),
            ("tbogt-perfect-dance-hercules", [-430.0, 350.0]),
        ])
    );
}
