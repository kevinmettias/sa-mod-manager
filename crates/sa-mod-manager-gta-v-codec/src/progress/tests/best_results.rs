//! The result sections of the progress table: medals, places, properties and
//! the collections the completion list leaves out.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::*;

const MISSION_GOLDS: usize = 0x28;

const MISSION_RESULTS: Section = Section { index: 19, at: 0x1a50, count: 80 };
const STRANGER_RESULTS: Section = Section { index: 20, at: 0x21d0, count: 63 };
const MEDALS: Section = Section { index: 21, at: 0x27b8, count: 39 };
const PLACES: Section = Section { index: 22, at: 0x2b60, count: 9 };
const PROPERTIES: Section = Section { index: 23, at: 0x2c38, count: 16 };
const PEYOTES: Section = Section { index: 24, at: 0x2c48, count: 27 };
const MURDER_MYSTERY: Section = Section { index: 25, at: 0x2c63, count: 7 };
const SALE_SIGNS: Section = Section { index: 26, at: 0x2c6a, count: 15 };

fn table(results: SavedResults) -> Table
{
    let fixture = Fixture { results: Some(results), ..Fixture::default() };
    return Table::of(fixture.save());
}

impl Table
{
    /// The done flag and the best result of the record with this label, when
    /// the save can reach it.
    fn result(&self, section: &Section, label: &str) -> Option<(u32, i32)>
    {
        assert_eq!(self.count(section), section.count);
        for index in 0..section.count
        {
            let record = section.at + index * COMPLETION_RECORD;
            if read_label(&self.save, self.origin + record).as_deref() == Some(label)
            {
                return Some((self.u32(record + LABEL_SIZE), self.i32(record + LABEL_SIZE + 4)));
            }
        }
        return None;
    }

    fn item_bytes(&self, section: &Section) -> &[u8]
    {
        assert_eq!(self.count(section), section.count);
        let start = self.origin + section.at;
        return self.save.get(start..start + section.count).expect("section");
    }
}

#[test]
fn a_mission_keeps_its_best_result_and_only_a_full_one_is_gold()
{
    let table = table(SavedResults {
        missions: vec![(0, 1, 75.0), (13, 1, 100.0), (17, 1, 99.9), (26, 1, 100.0)],
        golds: 2,
        ..SavedResults::default()
    });
    assert_eq!(table.result(&MISSION_RESULTS, "ARM1"), Some((1, 75)));
    assert_eq!(table.result(&MISSION_RESULTS, "CHN2"), Some((1, 100)));
    assert_eq!(table.result(&MISSION_RESULTS, "FAM1"), Some((1, 99)));
    assert_eq!(table.result(&MISSION_RESULTS, "FINC1"), Some((1, 100)));
    assert_eq!(table.result(&MISSION_RESULTS, "ARM2"), Some((0, 0)));
    // A planning scene has no objectives, so it has no record here.
    assert_eq!(table.result(&MISSION_RESULTS, "FIB4I"), None);
    assert_eq!(table.i32(MISSION_GOLDS), 2);
}

#[test]
fn a_mission_of_another_heist_approach_has_no_label()
{
    let undecided = table(SavedResults::default());
    for label in ["JHP1A", "JHP1B", "DHP2B", "AHP1", "FHPRA", "FHPRB"]
    {
        assert_eq!(undecided.result(&MISSION_RESULTS, label), None, "{label}");
    }
    let decided = table(SavedResults {
        choices: vec![("INT_HEIST_CHOICE_JEWEL", 1), ("INT_HEIST_CHOICE_FINALE", 9)],
        // Passed under an earlier choice, so its medal still counts.
        missions: vec![(68, 1, 100.0)],
        ..SavedResults::default()
    });
    for label in ["JHP1A", "JHP2A", "FHPRB", "FHPD"]
    {
        assert_eq!(decided.result(&MISSION_RESULTS, label), Some((0, 0)), "{label}");
    }
    for label in ["JHP1B", "DHP2B", "FHPRA", "FHPC1"]
    {
        assert_eq!(decided.result(&MISSION_RESULTS, label), None, "{label}");
    }
    assert_eq!(decided.result(&MISSION_RESULTS, "AHP1"), Some((1, 100)));
}

#[test]
fn a_stranger_is_done_when_the_passed_flag_is_set()
{
    let table = table(SavedResults {
        // 19 is met and unlocked, 63 is passed.
        strangers: vec![("RC_ABIGAIL_2", 19, 0.0), ("RC_BARRY_3A", 63, 75.0)],
        ..SavedResults::default()
    });
    assert_eq!(table.result(&STRANGER_RESULTS, "RC_ABIGAIL_2"), Some((0, 0)));
    assert_eq!(table.result(&STRANGER_RESULTS, "RC_BARRY_3A"), Some((1, 75)));
    assert_eq!(table.result(&STRANGER_RESULTS, "RC_MRS_PHILIPS_1"), Some((0, 0)));
}

#[test]
fn lessons_and_rounds_take_the_best_medal_of_any_character()
{
    let table = table(SavedResults {
        rampages: [2, 1, 0, 0, 3],
        lessons: vec![(0, "PSC_FlyLow", 1), (2, "PSC_FlyLow", 3), (1, "PSC_Landing", 2)],
        rounds: vec![(0, 0, 1), (1, 0, 3), (2, 17, 2)],
        ..SavedResults::default()
    });
    assert_eq!(table.result(&MEDALS, "RAMPAGE_1"), Some((1, 2)));
    assert_eq!(table.result(&MEDALS, "RAMPAGE_3"), Some((0, 0)));
    assert_eq!(table.result(&MEDALS, "RAMPAGE_5"), Some((1, 3)));
    assert_eq!(table.result(&MEDALS, "FLIGHT_LOW"), Some((1, 3)));
    assert_eq!(table.result(&MEDALS, "FLIGHT_LANDING"), Some((1, 2)));
    assert_eq!(table.result(&MEDALS, "RANGE_0"), Some((1, 3)));
    assert_eq!(table.result(&MEDALS, "RANGE_17"), Some((1, 2)));
    // No medal with the rail gun: this game may not have it.
    assert_eq!(table.result(&MEDALS, "RANGE_18"), None);
}

#[test]
fn one_rail_gun_medal_brings_in_all_of_its_rounds()
{
    let table = table(SavedResults { rounds: vec![(1, 20, 1)], ..SavedResults::default() });
    assert_eq!(table.result(&MEDALS, "RANGE_20"), Some((1, 1)));
    assert_eq!(table.result(&MEDALS, "RANGE_21"), Some((0, 0)));
}

#[test]
fn places_owners_and_collections_are_read_in_order()
{
    let table = table(SavedResults {
        triathlons: [1, 3, 0],
        // The seventh race is in the save, but the game cannot start it.
        races: [2, 0, 0, 0, 0, 1, 1],
        owners: vec![
            ("PROPERTY_TOWING_IMPOUND", 1),
            ("PROPERTY_BAR_PITCHERS", 0),
            ("PROPERTY_BAR_STRIP_CLUB", 2),
        ],
        // The last word is the secret plants', which do not count.
        peyotes: [1 | 1 << 14, 1 << 5, 1, 0x7f],
        murder_mystery: 0b100_0001,
        sale_signs: 1 << 14,
        ..SavedResults::default()
    });
    assert_eq!(table.result(&PLACES, "TRI_1"), Some((1, 1)));
    assert_eq!(table.result(&PLACES, "TRI_2"), Some((1, 3)));
    assert_eq!(table.result(&PLACES, "TRI_3"), Some((0, 0)));
    assert_eq!(table.result(&PLACES, "OFFROAD_1"), Some((1, 2)));
    assert_eq!(table.result(&PLACES, "OFFROAD_6"), Some((1, 1)));
    let owners = table.item_bytes(&PROPERTIES);
    assert_eq!(owners, [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 3]);
    assert_eq!(table.done_flags(&PEYOTES), [0, 14, 20, 21]);
    assert_eq!(table.done_flags(&MURDER_MYSTERY), [0, 6]);
    assert_eq!(table.done_flags(&SALE_SIGNS), [14]);
}

#[test]
fn a_part_the_save_lacks_is_unrecorded_and_the_others_keep_their_place()
{
    let lacking = table(SavedResults {
        sale_signs: 1,
        without: Some("SAVED_RANDOM_CHARACTERS"),
        ..SavedResults::default()
    });
    assert_eq!(lacking.count(&STRANGER_RESULTS), 0);
    assert_eq!(lacking.count(&MISSION_RESULTS), MISSION_RESULTS.count);
    assert_eq!(lacking.done_flags(&SALE_SIGNS), [0]);

    let without_any = Table::of(Fixture::default().save());
    for section in [
        MISSION_RESULTS, STRANGER_RESULTS, MEDALS, PLACES, PROPERTIES, PEYOTES, MURDER_MYSTERY,
        SALE_SIGNS,
    ]
    {
        assert_eq!(without_any.count(&section), 0);
    }
    assert_eq!(without_any.i32(MISSION_GOLDS), -1);
    assert_eq!(without_any.save.len(), lacking.save.len() - lacking.origin + without_any.origin);
}

#[test]
fn who_the_ending_took_is_read_from_the_story_and_not_from_the_missions()
{
    const MICHAEL_KILLED: usize = 0x2d78;
    const TREVOR_KILLED: usize = 0x2d7c;
    let table = table(SavedResults { kept: vec![("FLAG_TREVOR_KILLED", 1)], ..SavedResults::default() });
    assert_eq!([table.i32(MICHAEL_KILLED), table.i32(TREVOR_KILLED)], [0, 1]);
    let bare = Table::of(Fixture::default().save());
    assert_eq!([bare.i32(MICHAEL_KILLED), bare.i32(TREVOR_KILLED)], [-1, -1]);
}
