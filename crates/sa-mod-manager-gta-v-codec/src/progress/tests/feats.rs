//! What the game's own list has no entry for: the parachute jumps, the stock car
//! races, the stunt plane trials, and the figures behind three achievements.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::*;

const COUNTS_AT: usize = 0x2fdc;
const FIGURES_AT: usize = 0x2fec;
pub(super) const PARACHUTE_JUMPS: Section = Section { index: 1, at: 0x2ff8, count: 13 };
const STOCK_CARS: Section = Section { index: 2, at: 0x3005, count: 5 };
const PLANE_TRIALS: Section = Section { index: 3, at: 0x300a, count: 5 };

fn save_with(results: SavedResults) -> Fixture
{
    return Fixture {
        int_stats: vec![
            ("SP0_MONEY_TOTAL_SPENT", 845_654),
            ("SP1_MONEY_TOTAL_SPENT", 814_028),
            ("SP2_MONEY_TOTAL_SPENT", 290_620),
        ],
        results: Some(results),
        ..Fixture::default()
    };
}

fn counts(table: &Table) -> [u32; 4]
{
    return [0, 1, 2, 3].map(|part| return table.u32(COUNTS_AT + part * 4));
}

fn bytes(table: &Table, part: &Section) -> Vec<u8>
{
    let at = table.origin + part.at;
    return table.save[at..at + part.count].to_vec();
}

#[test]
fn every_jump_race_and_figure_has_its_place()
{
    let table = Table::of(
        save_with(SavedResults {
            kept: vec![
                ("BJ_iCompletedFlags", 0b1_0000_0000_1001),
                ("COUNTRY_RACE_bGauntletUnlocked", 1),
                ("COUNTRY_RACE_bMarshallUnlocked", 1),
                ("RE_NUMBER_OF_PEDS_DELIVERED", 3),
                ("Profloss", -30_411),
            ],
            ..SavedResults::default()
        })
        .save(),
    );
    assert_eq!(counts(&table), [3, 13, 5, 5]);
    let figures = [0, 1, 2].map(|figure| return table.i32(FIGURES_AT + figure * 4));
    assert_eq!(figures, [3, -30_411, 845_654 + 814_028 + 290_620]);
    assert_eq!(bytes(&table, &PARACHUTE_JUMPS), [1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(bytes(&table, &STOCK_CARS), [0, 1, 0, 0, 1]);
}

/// The limits are the ones of the game's script: gold and bronze are written there,
/// and silver ends halfway between them.
#[test]
fn a_stunt_plane_trial_has_the_medal_of_its_best_time()
{
    let medals = |trial_times: [f32; 5]| {
        let table = Table::of(save_with(SavedResults { trial_times, ..SavedResults::default() }).save());
        return bytes(&table, &PLANE_TRIALS);
    };
    assert_eq!(medals([70.0, 75.0, 72.0, 120.0, 115.0]), [3; 5]);
    assert_eq!(medals([71.0, 97.0, 96.0, 145.0, 147.0]), [2; 5]);
    assert_eq!(medals([101.0, 98.0, 97.0, 146.0, 148.0]), [1; 5]);
    assert_eq!(medals([131.0, 121.0, 121.0, 171.0, 181.0]), [0; 5]);
    assert_eq!(medals([0.0, -1.0, f32::NAN, 0.0, 0.0]), [0; 5], "never flown");
}

#[test]
fn a_record_the_save_lacks_has_no_items()
{
    let nothing = Table::of(Fixture { results: None, ..Fixture::default() }.save());
    assert_eq!(counts(&nothing), [0; 4]);
    for (lacking, wanted) in [
        ("BASEJUMP_SAVED_STRUCT", [3, 0, 5, 5]),
        ("COUNTRY_RACE_SAVED_STRUCT", [3, 13, 0, 5]),
        ("SPTT_DATA_SAVED_STRUCT", [3, 13, 5, 0]),
        ("FINANCE_SAVED_ARRAY", [0, 13, 5, 5]),
    ]
    {
        let results = SavedResults { without: Some(lacking), ..SavedResults::default() };
        assert_eq!(counts(&Table::of(save_with(results).save())), wanted, "without {lacking}");
    }
}
