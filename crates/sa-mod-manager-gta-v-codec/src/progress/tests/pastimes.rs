//! What the story keeps a record of one by one: bail jobs, golden peyote plants,
//! garages, hold-ups, the hunt, and the objectives of the missions.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::*;
use crate::jooat::stat_hash;

const COUNTS_AT: usize = 0x30a8;
const NUMBERS_AT: usize = 0x30bc;
const BAIL_JOBS_AT: usize = 0x30d4;
const VEHICLE_HOMES_AT: usize = 0x30d8;
const SHOPS_AT: usize = 0x30e4;
const OBJECTIVES_AT: usize = 0x30f8;
const OBJECTIVE_SIZE: usize = 8;

fn save_of(results: SavedResults, int_stats: Vec<(&'static str, i32)>) -> Table
{
    return Table::of(Fixture { results: Some(results), int_stats, ..Fixture::default() }.save());
}

fn counts(table: &Table) -> [u32; 5]
{
    return [0, 1, 2, 3, 4].map(|list| return table.u32(COUNTS_AT + list * 4));
}

fn numbers(table: &Table) -> [i32; 6]
{
    return [0, 1, 2, 3, 4, 5].map(|number| return table.i32(NUMBERS_AT + number * 4));
}

/// The items of a list that are done, by their place in it.
fn done(table: &Table, at: usize, count: usize) -> Vec<usize>
{
    let at = table.origin + at;
    return (0..count).filter(|item| return table.save[at + item] == 1).collect();
}

/// What the table has for the statistic of an objective.
fn objective(table: &Table, name: &str) -> Option<i32>
{
    let count = usize::try_from(counts(table)[4]).expect("a small count");
    let place = (0..count).find(|place| return table.u32(OBJECTIVES_AT + place * OBJECTIVE_SIZE) == stat_hash(name))?;
    return Some(table.i32(OBJECTIVES_AT + place * OBJECTIVE_SIZE + 4));
}

#[test]
fn a_target_brought_in_dead_and_a_shop_never_held_up_do_not_count()
{
    let table = save_of(
        SavedResults {
            kept: vec![
                // All four jobs are done, and the first and the third target were killed.
                ("Launcher_Bit_Flags", 0b0101_1111),
                ("VEHGEN_14", 1 << 5),
                ("VEHGEN_23", 1 << 5 | 1),
                // This bit alone is no ownership.
                ("VEHGEN_12", 1),
                ("ShopRob_NumTimesRobbed0", 1),
                ("ShopRob_NumTimesRobbed18", 4),
            ],
            ..SavedResults::default()
        },
        Vec::new(),
    );
    assert_eq!(done(&table, BAIL_JOBS_AT, 4), [1, 3]);
    assert_eq!(done(&table, VEHICLE_HOMES_AT, 12), [2, 11]);
    assert_eq!(done(&table, SHOPS_AT, 19), [0, 18]);
}

#[test]
fn seven_golden_plants_stay_seven_once_the_hunt_is_open()
{
    let hunt = |bits: i32| {
        let results = SavedResults { kept: vec![("spInitBitset", bits)], ..SavedResults::default() };
        return numbers(&save_of(results, vec![("HUNTING_HISCORE_FREE_MODE", 79), ("CHALLENGE_FREE_MODE1", 5)]));
    };
    assert_eq!(hunt(3 << 11), [3, 0, 79, -1, 5, -1]);
    assert_eq!(hunt(1 << 7), [7, 0, 79, -1, 5, -1]);
    assert_eq!(hunt(1 << 7 | 1 << 10), [7, 1, 79, -1, 5, -1]);
}

#[test]
fn an_objective_keeps_its_best_result_and_the_other_approach_has_none()
{
    let stats = vec![("MS_ARM1_WINNER", 2), ("MS_AH3A_TIME", 900_000), ("MS_AH3B_TIME", 0), ("MS_TON5_UNHOOK", 1)];
    // The raid with the fire crew was passed.
    let passed = items::MISSION_RESULTS.iter().find(|mission| return mission.label == "AH3a").expect("the raid").index;
    let table = save_of(SavedResults { missions: vec![(passed, 1, 50.0)], ..SavedResults::default() }, stats);
    assert_eq!(objective(&table, "MS_ARM1_WINNER"), Some(2));
    assert_eq!(objective(&table, "MS_AH3A_TIME"), Some(900_000));
    assert_eq!(objective(&table, "MS_AH3B_TIME"), None, "only one approach can be played again");
    assert_eq!(objective(&table, "MS_TON5_UNHOOK"), Some(1));
    assert_eq!(objective(&table, "MS_ARM2_TIME"), Some(-1), "a statistic the save lacks is not 0");
}

#[test]
fn a_save_without_the_records_has_none_of_the_lists()
{
    let nothing = Table::of(Fixture { results: None, ..Fixture::default() }.save());
    assert_eq!(counts(&nothing), [0; 5]);
    let whole = save_of(SavedResults::default(), vec![("MS_ARM1_WINNER", 0)]);
    assert_eq!(counts(&whole), [6, 4, 12, 19, 318]);
    for (lacking, wanted) in [
        ("BAIL_BOND_SAVED_STRUCT", [6, 0, 12, 19, 0]),
        ("VEHICLE_GEN_SAVED_DATA_STRUCT", [6, 4, 0, 19, 0]),
        ("SHOPROBBERIES_SAVED_STRUCT", [6, 4, 12, 0, 0]),
    ]
    {
        let results = SavedResults { without: Some(lacking), ..SavedResults::default() };
        assert_eq!(counts(&save_of(results, Vec::new())), wanted, "without {lacking}");
    }
}
