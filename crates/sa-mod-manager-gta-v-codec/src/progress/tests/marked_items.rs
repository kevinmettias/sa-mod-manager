//! Marking items: change the table, encode, decode, and look at everything the
//! game keeps about the item.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::super::body_edit::BodyEdit;
use super::super::decoded::Section as Part;
use super::*;
use crate::{decrypt_save_with_key, encrypt_save_with_key};

const KEY: [u8; 32] = [0; 32];

/// A save that keeps every record a mark can touch, all of it at nothing.
fn fixture(results: SavedResults) -> Fixture
{
    let int_stats = items::COUNTERS
        .iter()
        .chain(&["PERCENT_USJS", "PERCENT_HIDDEN_PACKAGES", "NUM_HIDDEN_PACKAGES_5"])
        .chain(&["NUM_HIDDEN_PACKAGES_6", "NUM_HIDDEN_PACKAGES_7", "PERCENT_STORY_MISSIONS"])
        .chain(&["PERCENT_AMBIENT_MISSIONS", "PERCENT_ODDJOBS"])
        .map(|name| return (*name, 0))
        .collect();
    return Fixture {
        int_stats,
        wide_stats: [
            "SP_PSTAT_BOOL0", "SP_PSTAT_BOOL1", "SP_PSTAT_BOOL2", "SP_PSTAT_BOOL3",
            "SP_PSTAT_BOOL4", "SP_PSTAT_BOOL5", "SP_PSTAT_BOOL6", "USJS_FOUND_MASK",
            "USJS_COMPLETED_MASK",
        ]
        .map(|name| return (name, 0))
        .to_vec(),
        float_stats: vec![("TOTAL_PROGRESS_MADE", 0.0)],
        results: Some(results),
        ..Fixture::default()
    };
}

/// A decoded save a test changes the table of.
struct Marked
{
    decoded: Vec<u8>,
    origin: usize,
}

impl Marked
{
    fn of(fixture: &Fixture) -> Self
    {
        let save = fixture.save();
        let origin = save.len() + TABLE_MARKER.len();
        return Self { decoded: decrypt_save_with_key(&save, &KEY).expect("a plain save"), origin };
    }

    fn new() -> Self
    {
        return Self::of(&fixture(SavedResults::default()));
    }

    fn at(&self, part: Part, item: usize) -> (usize, usize)
    {
        let layout = part.layout();
        return (self.origin + layout.value_of(item).expect("item"), layout.width);
    }

    fn value(&self, part: Part, item: usize) -> i32
    {
        let (at, width) = self.at(part, item);
        return match width
        {
            1 => i32::from(self.decoded[at]),
            _ => read_u32_be(&self.decoded, at).expect("value").cast_signed(),
        };
    }

    fn values(&self, part: Part) -> Vec<i32>
    {
        return (0..part.layout().items).map(|item| return self.value(part, item)).collect();
    }

    /// Change items, write the save and decode it again.
    fn try_set(&self, changes: &[(Part, usize, i32)]) -> Result<Self, String>
    {
        let mut edited = self.decoded.clone();
        for (part, item, value) in changes
        {
            let (at, width) = self.at(*part, *item);
            let bytes = value.to_be_bytes();
            edited[at..at + width].copy_from_slice(&bytes[4 - width..]);
        }
        let written = encrypt_save_with_key(&edited, &KEY).map_err(|error| return error.to_string())?;
        let decoded = decrypt_save_with_key(&written, &KEY).expect("decodes again");
        return Ok(Self { decoded, origin: self.origin });
    }

    fn set(&self, changes: &[(Part, usize, i32)]) -> Self
    {
        let set = self.try_set(changes).unwrap_or_else(|error| panic!("{changes:?}: {error}"));
        for (part, item, value) in changes
        {
            assert_eq!(set.value(*part, *item), *value, "{part:?} {item}");
        }
        return set;
    }

    fn refusal(&self, part: Part, item: usize, value: i32) -> String
    {
        return self.try_set(&[(part, item, value)]).err().expect("refused");
    }

    fn body<Value>(&self, read: impl Fn(&BodyEdit<'_, '_>) -> Result<Value, String>) -> Value
    {
        let body = &self.decoded[HEADER_SIZE..self.origin - TABLE_MARKER.len()];
        let container = Container::parse(body).expect("container");
        return read(&BodyEdit::new(&container).expect("script")).expect("value");
    }

    fn int(&self, path: &[&str]) -> i32
    {
        return self.body(|body| return body.int(path));
    }

    fn stat(&self, name: &str) -> i32
    {
        return self.body(|body| return body.stat(name));
    }

    fn is_listed(&self, part: Part, labels: &[&str], label: &str) -> bool
    {
        let item = labels.iter().position(|name| return *name == label).expect("label");
        return self.value(part, item) == 1;
    }

    fn percentage(&self) -> f32
    {
        return f32::from_bits(read_u32_be(&self.decoded, self.origin + 0x10).expect("percentage"));
    }

    /// The save without its table.
    fn save(&self) -> &[u8]
    {
        return &self.decoded[..self.origin - TABLE_MARKER.len()];
    }
}

fn place(labels: &[&str], label: &str) -> usize
{
    return labels.iter().position(|name| return *name == label).expect("label");
}

#[test]
fn the_places_of_the_items_are_the_ones_the_table_is_built_with()
{
    for (part, section) in [
        (Part::Hobbies, &HOBBIES),
        (Part::RandomEvents, &RANDOM_EVENTS),
        (Part::Miscellaneous, &MISCELLANEOUS),
        (Part::Friends, &FRIENDS),
        (Part::OptionalActivities, &OPTIONAL_ACTIVITIES),
        (Part::LetterScraps, &LETTER_SCRAPS),
        (Part::SpaceshipParts, &SPACESHIP_PARTS),
        (Part::EpsilonTracts, &EPSILON_TRACTS),
        (Part::NuclearWaste, &NUCLEAR_WASTE),
        (Part::SubmarinePieces, &SUBMARINE_PIECES),
        (Part::StuntJumps, &STUNT_JUMPS_COMPLETED),
        (Part::Bridges, &BRIDGES),
        (Part::KnifeFlights, &KNIFE_FLIGHTS),
        (Part::WildlifePhotos, &WILDLIFE),
        (Part::MonkeyMosaics, &MOSAICS),
        (Part::ParachuteJumps, &feats::PARACHUTE_JUMPS),
    ]
    {
        let layout = part.layout();
        assert_eq!((layout.at, layout.items), (section.at, section.count), "{part:?}");
    }
}

/// Every item of a collection that has its own counter, one after the other,
/// and all of them back again: the save is the one it started from.
#[test]
fn a_collection_counts_what_is_marked_and_forgets_what_is_taken_back()
{
    let start = Marked::new();
    for (part, counter) in [
        (Part::LetterScraps, "NUM_HIDDEN_PACKAGES_0"),
        (Part::SpaceshipParts, "NUM_HIDDEN_PACKAGES_1"),
        (Part::EpsilonTracts, "NUM_HIDDEN_PACKAGES_2"),
        (Part::NuclearWaste, "NUM_HIDDEN_PACKAGES_3"),
        (Part::SubmarinePieces, "NUM_HIDDEN_PACKAGES_4"),
        (Part::Bridges, "SP_UNDER_THE_BRIDGE_COUNT"),
        (Part::KnifeFlights, "SP_KNIFE_FLIGHTS_COUNT"),
        (Part::WildlifePhotos, "NUM_HIDDEN_PACKAGES_7"),
        (Part::Peyotes, "NUM_HIDDEN_PACKAGES_5"),
    ]
    {
        let mut marked = start.set(&[(part, 0, 1)]);
        assert_eq!(marked.stat(counter), 1, "{part:?}");
        assert_eq!(marked.values(part).iter().sum::<i32>(), 1, "{part:?}");
        let items = part.layout().items;
        let rest: Vec<_> = (1..items).map(|item| return (part, item, 1)).collect();
        marked = marked.set(&rest);
        assert_eq!(usize::try_from(marked.stat(counter)), Ok(items), "{part:?}");
        let back: Vec<_> = (0..items).map(|item| return (part, item, 0)).collect();
        marked = marked.set(&back);
        assert_eq!(marked.stat(counter), 0, "{part:?}");
        if !matches!(part, Part::Bridges | Part::KnifeFlights)
        {
            assert_eq!(marked.save(), start.save(), "{part:?}");
        }
    }
}

#[test]
fn letter_scraps_and_spaceship_parts_have_a_second_copy_of_their_flags()
{
    let marked = Marked::new().set(&[(Part::LetterScraps, 45, 1), (Part::SpaceshipParts, 3, 1)]);
    let copy = |group: &str, word: &str| return marked.int(&[group, word]);
    assert_eq!(copy("LETTER_SCRAPS_SAVED_STRUCT", "GLOBAL_SCRAP_DATA_iScrap32to63"), 1 << 13);
    assert_eq!(copy("LETTER_SCRAPS_SAVED_STRUCT", "GLOBAL_SCRAP_DATA_iScrap0to31"), 0);
    assert_eq!(copy("SPACESHIP_PARTS_SAVED_STRUCT", "GLOBAL_SCRAP_DATA_iScrap0to31"), 8);
    // Two of the 130 the pause menu counts.
    assert_eq!(marked.stat("PERCENT_HIDDEN_PACKAGES"), 1);
}

#[test]
fn a_jump_that_is_completed_is_found_and_half_of_them_are_enough_for_the_list()
{
    let start = Marked::of(&fixture(SavedResults {
        kept: vec![("STUNT_JUMPS_iStuntJumpsCompleted", 24)],
        ..SavedResults::default()
    }));
    let jumps: Vec<_> = (0..24).map(|jump| return (Part::StuntJumps, jump, 1)).collect();
    let marked = start.set(&jumps);
    assert_eq!((marked.stat("USJS_COMPLETED"), marked.stat("USJS_FOUND")), (24, 24));
    assert_eq!(marked.stat("PERCENT_USJS"), 48);
    assert!(!marked.is_listed(Part::Miscellaneous, &items::MISCELLANEOUS, "SC_MSC_STJ"));

    let marked = marked.set(&[(Part::StuntJumps, 49, 1)]);
    assert!(marked.is_listed(Part::Miscellaneous, &items::MISCELLANEOUS, "SC_MSC_STJ"));
    assert_eq!(marked.stat("NUM_MISC_COMPLETED"), 1);
    assert_eq!(marked.percentage().to_bits(), 0.5f32.to_bits());

    let marked = marked.set(&[(Part::StuntJumps, 0, 0), (Part::StuntJumps, 1, 0)]);
    assert!(!marked.is_listed(Part::Miscellaneous, &items::MISCELLANEOUS, "SC_MSC_STJ"));
    // A jump stays found, and the scripts' copy never runs ahead of the count.
    assert_eq!((marked.stat("USJS_COMPLETED"), marked.stat("USJS_FOUND")), (23, 25));
    assert_eq!(marked.int(&["STUNT_JUMPS_SAVED_STRUCT", "STUNT_JUMPS_iStuntJumpsCompleted"]), 23);
}

#[test]
fn what_the_game_has_closed_cannot_be_taken_back()
{
    let closed = Marked::of(&Fixture {
        done: vec!["SC_CO_DLS1"],
        wildlife: (1 << 4) | 1,
        mosaics: [1, -1],
        ..fixture(SavedResults {
            peyotes: [1, 0, 0, 0],
            sale_signs: 1,
            kept: vec![("PEYOTE_PROGRESSION_COMPLETE", 1), ("FLAG_FOR_SALE_SIGNS_DESTROYED", 1)],
            ..SavedResults::default()
        })
    });
    let closed = closed.set(&[(Part::LetterScraps, 7, 1)]);
    for part in [Part::LetterScraps, Part::WildlifePhotos, Part::MonkeyMosaics, Part::Peyotes, Part::SaleSigns]
    {
        let item = if part == Part::LetterScraps { 7 } else { 0 };
        assert!(closed.refusal(part, item, 0).contains("given its reward"), "{part:?}");
    }
}

#[test]
fn collections_with_an_order_keep_it()
{
    let start = Marked::new();
    assert!(start.refusal(Part::EpsilonTracts, 2, 1).contains("before number 1"));
    let tracts = start.set(&[(Part::EpsilonTracts, 0, 1), (Part::EpsilonTracts, 1, 1)]);
    assert!(tracts.refusal(Part::EpsilonTracts, 0, 0).contains("before number 1"));

    assert!(start.refusal(Part::MurderMystery, 5, 1).contains("only after"));
    let steps: Vec<_> = (0..7).map(|step| return (Part::MurderMystery, step, 1)).collect();
    let solved = start.set(&steps);
    assert_eq!(solved.int(&["MURDER_MYSTERY_PROGRESS"]), 127);

    let mosaics: Vec<_> = (0..49).map(|mosaic| return (Part::MonkeyMosaics, mosaic, 1)).collect();
    let mosaics = start.set(&mosaics);
    assert_eq!(mosaics.stat("NUM_HIDDEN_PACKAGES_6"), 49);
    assert!(mosaics.refusal(Part::MonkeyMosaics, 49, 1).contains("in the game"));
}

#[test]
fn taking_a_plant_back_forgets_the_animal_of_that_kind()
{
    // Two land plants with animals 1 and 28, a bird, and a sea animal.
    let seen = (1 << 1) | (1 << 28) | (1 << 2) | (1 << 17) | (1 << 29);
    let start = Marked::of(&fixture(SavedResults {
        peyotes: [0b11, 1, 1, 0],
        kept: vec![("PEYOTE_ANIMAL_SEEN", seen)],
        ..SavedResults::default()
    }));
    let marked = start.set(&[(Part::Peyotes, 0, 0)]);
    assert_eq!(marked.int(&["PEYOTE_ANIMAL_SEEN"]), seen & !(1 << 1));
    // Bird 0 is plant 15, sea animal 0 is plant 21.
    let marked = marked.set(&[(Part::Peyotes, 15, 0), (Part::Peyotes, 21, 0)]);
    assert_eq!(marked.int(&["PEYOTE_ANIMAL_SEEN"]), (1 << 28) | (1 << 2));
}

#[test]
fn all_wildlife_photographs_together_are_noted_as_sent()
{
    let start = Marked::new();
    let all: Vec<_> = (0..20).map(|animal| return (Part::WildlifePhotos, animal, 1)).collect();
    let marked = start.set(&all);
    let word = |marked: &Marked| return marked.int(&["WILDLIFE_PHOTOGRAPHY_FLAGS"]).cast_unsigned();
    assert_eq!(word(&marked) & 0b11, 0b10);
    let marked = marked.set(&[(Part::WildlifePhotos, 19, 0)]);
    assert_eq!(word(&marked) & (0b11 | 1 << 31), 0);
}

#[test]
fn a_random_event_is_noted_where_the_game_decides_to_offer_it()
{
    let start = Marked::new();
    // One variation of a kind, and a kind with a single entry.
    let (van, atm) =
        (place(&items::RANDOM_EVENTS, "RE49D"), place(&items::RANDOM_EVENTS, "RE2A"));
    let marked = start.set(&[(Part::RandomEvents, van, 1), (Part::RandomEvents, atm, 1)]);
    let kind = |marked: &Marked, number: u32| {
        return marked.int(&["RANDOM_EVENTS_SAVED", "RE_VAR_COMPLETE", &format!("RAND_EVENT_Var{number}")]);
    };
    assert_eq!((kind(&marked, 9), kind(&marked, 1)), (1 << 3, 1));
    assert_eq!(marked.stat("NUM_RNDEVENTS_COMPLETED"), 2);
    let back = marked.set(&[(Part::RandomEvents, van, 0), (Part::RandomEvents, atm, 0)]);
    assert_eq!((kind(&back, 9), kind(&back, 1)), (0, 0));

    // The game counts the first 14 of them and gives the whole share for those.
    let many: Vec<_> = (0..20).map(|event| return (Part::RandomEvents, event, 1)).collect();
    let marked = start.set(&many);
    assert_eq!(marked.stat("NUM_RNDEVENTS_COMPLETED"), 14);
    assert_eq!(marked.percentage().to_bits(), 5.0f32.to_bits());
    assert_eq!(marked.stat("PERCENT_AMBIENT_MISSIONS"), 14 * 100 / 34);
}

#[test]
fn every_event_of_the_list_has_a_place_of_its_own()
{
    let mut places: Vec<(u32, Option<u32>)> = Vec::new();
    for (event, label) in items::EVENTS.iter().zip(items::RANDOM_EVENTS)
    {
        assert_eq!(event.label, label);
        assert!(!places.contains(&(event.kind, event.variation)), "{label}");
        places.push((event.kind, event.variation));
    }
}

#[test]
fn a_race_opens_the_next_one_and_has_to_be_open_itself()
{
    let start = Marked::of(&fixture(SavedResults {
        kept: vec![("iStreetRaceUnlocked", 1)],
        ..SavedResults::default()
    }));
    let hobby = |label: &str| return place(&items::HOBBIES, label);
    assert!(start.refusal(Part::Hobbies, hobby("SC_MG_OFF2"), 1).contains("race 2"));
    assert!(start.refusal(Part::Hobbies, hobby("SC_MG_SRAP"), 1).contains("race 3"));
    let marked = start.set(&[
        (Part::Hobbies, hobby("SC_MG_OFF2"), 1),
        (Part::Hobbies, hobby("SC_MG_OFF1"), 1),
        (Part::Hobbies, hobby("SC_MG_TRI1"), 1),
        // The list names the third street race first; the game opens it second.
        (Part::Hobbies, hobby("SC_MG_SRCC"), 1),
        (Part::Hobbies, hobby("SC_MG_SRLS"), 1),
        (Part::Hobbies, hobby("SC_MG_SCAB"), 1),
    ]);
    assert_eq!(marked.int(&["OFFROAD_SAVED_STRUCT", "OFFROAD_eCurrentRace"]), 2);
    assert_eq!(marked.int(&["TRIATHLON_SAVED_STRUCT", "TRIATHLON_eCurrentUnlock"]), 1);
    assert_eq!(marked.int(&["STREET_RACE_SAVED_STRUCT", "iStreetRaceUnlocked"]), 0b111);
    assert_eq!(marked.int(&["STREET_RACE_SAVED_STRUCT", "iStreetRaceWon"]), 0b11);
    assert_eq!(marked.int(&["STREET_RACE_SAVED_STRUCT", "eStreetRaceToUnlock"]), 2);
    assert_eq!(marked.int(&["SEA_RACE_SAVED_STRUCT", "iSeaRaceWon"]), 0b1000);
    assert_eq!(marked.stat("NUM_MINIGAMES_COMPLETED"), 6);
    // Triathlon 1, then the first two off-road races, each in third place.
    assert_eq!(marked.values(Part::Places), [3, 0, 0, 3, 3, 0, 0, 0, 0]);

    let first = marked.set(&[(Part::Places, 3, 1)]);
    assert_eq!(first.value(Part::Places, 3), 1);
    assert!(first.refusal(Part::Places, 5, 1).contains("done before"));
    let back = first.set(&[(Part::Hobbies, hobby("SC_MG_OFF1"), 0)]);
    assert_eq!(back.value(Part::Places, 3), 0);
}

/// One entry stands for six jumps, the other for seven, and the last of all
/// thirteen brings the parachute.
#[test]
fn the_parachute_jumps_are_done_kind_by_kind()
{
    let one_jump = fixture(SavedResults {
        kept: vec![("BJ_iCompletedFlags", 0b1000)],
        ..SavedResults::default()
    });
    let hobby = |label: &str| return place(&items::HOBBIES, label);
    let jumps = |marked: &Marked| return marked.int(&["BASEJUMP_SAVED_STRUCT", "BJ_iCompletedFlags"]);
    let parachute = |marked: &Marked| {
        let flags = ["FLOW_STRUCT", "MF_CONTROLS_STRUCT", "MF_CONTROL_FLAGIDS"];
        return marked.int(&[&flags[..], &["FLAG_EXTREME4_BJUMPS_FINISHED"]].concat());
    };
    let marked = Marked::of(&one_jump).set(&[(Part::Hobbies, hobby("SC_MG_BJUM"), 1)]);
    assert_eq!((jumps(&marked).count_ones(), parachute(&marked)), (6, 0));
    let all = marked.set(&[(Part::Hobbies, hobby("SC_MG_SKYD"), 1)]);
    assert_eq!((jumps(&all), parachute(&all)), (0x1fff, 1));
    let back = all.set(&[(Part::Hobbies, hobby("SC_MG_BJUM"), 0)]);
    assert_eq!((jumps(&back).count_ones(), parachute(&back)), (7, 0));
    assert_eq!(back.stat("NUM_MINIGAMES_COMPLETED"), 1);
}

/// A single jump sets its bit; the entry of its kind comes with the last one and goes
/// when one is taken back.
#[test]
fn the_entry_of_a_kind_of_jump_follows_its_single_jumps()
{
    let jumps = |marked: &Marked| return marked.int(&["BASEJUMP_SAVED_STRUCT", "BJ_iCompletedFlags"]);
    let one = Marked::new().set(&[(Part::ParachuteJumps, 12, 1)]);
    assert_eq!((jumps(&one), one.is_listed(Part::Hobbies, &items::HOBBIES, "SC_MG_BJUM")), (1 << 12, false));
    let rest = [3, 4, 5, 6, 8].map(|jump| return (Part::ParachuteJumps, jump, 1));
    let kind = one.set(&rest);
    assert!(kind.is_listed(Part::Hobbies, &items::HOBBIES, "SC_MG_BJUM"), "all six are done");
    assert!(!kind.is_listed(Part::Hobbies, &items::HOBBIES, "SC_MG_SKYD"), "the seven others are not");
    assert_eq!(kind.stat("NUM_MINIGAMES_COMPLETED"), 1);
    let back = kind.set(&[(Part::ParachuteJumps, 8, 0)]);
    assert!(!back.is_listed(Part::Hobbies, &items::HOBBIES, "SC_MG_BJUM"));
    assert_eq!(jumps(&back), 0b1_0000_0111_1000);
}

#[test]
fn entries_the_game_only_marks_can_be_marked_and_the_others_say_why_not()
{
    let start = Marked::new();
    let hobby = |label: &str| return place(&items::HOBBIES, label);
    let marked = start.set(&[
        (Part::Hobbies, hobby("SC_MG_TENN"), 1),
        (Part::Miscellaneous, place(&items::MISCELLANEOUS, "SC_MSC_CHP"), 1),
        (Part::Friends, 0, 1),
        (Part::OptionalActivities, 2, 1),
        (Part::OtherActivities, 0, 1),
    ]);
    assert_eq!(marked.int(&["TENNIS_SAVE_DATA", "TENNIS_iSavedFlags"]), 32);
    assert_eq!(marked.stat("NUM_MISC_COMPLETED"), 2);
    let back = marked.set(&[(Part::Hobbies, hobby("SC_MG_TENN"), 0)]);
    assert_eq!(back.int(&["TENNIS_SAVE_DATA", "TENNIS_iSavedFlags"]), 0);

    for (part, item) in [
        (Part::Hobbies, hobby("SC_MGPS1")),
        (Part::Hobbies, hobby("SC_MG_SHHAN")),
        (Part::Miscellaneous, place(&items::MISCELLANEOUS, "SC_MSC_STJ")),
        (Part::OptionalActivities, 0),
    ]
    {
        assert!(start.refusal(part, item, 1).contains("records of its own"), "{part:?} {item}");
    }
    // Missions, strangers and owners are only shown.
    let mut changed = start.decoded.clone();
    changed[start.origin + MISSIONS.at + 19] = 1;
    let refusal = encrypt_save_with_key(&changed, &KEY).expect_err("refused").to_string();
    assert!(refusal.contains("can hold on its own"), "{refusal}");
}

#[test]
fn a_better_result_moves_the_count_of_golds()
{
    let start = Marked::of(&fixture(SavedResults {
        missions: vec![(0, 1, 75.0), (1, 1, 100.0)],
        strangers: vec![("RC_ABIGAIL_1", 0b100, 60.0), ("RC_RAMPAGE_2", 0b100, 50.0)],
        rampages: [0, 1, 0, 0, 0],
        golds: 1,
        ..SavedResults::default()
    }));
    let golds = |marked: &Marked| return marked.int(&["FLOW_CUSTOM_STRUCT", "iMissionGolds"]);
    let marked = start.set(&[
        (Part::MissionResults, 0, 100),
        (Part::StrangerResults, 0, 100),
        (Part::Medals, 1, 3),
    ]);
    assert_eq!(golds(&marked), 4);
    let rampage = place(&items::STRANGER_RESULTS, "RC_RAMPAGE_2");
    assert_eq!(marked.value(Part::StrangerResults, rampage), 100);
    let marked = marked.set(&[(Part::MissionResults, 1, 99), (Part::Medals, 1, 2)]);
    assert_eq!((golds(&marked), marked.value(Part::StrangerResults, rampage)), (2, 75));

    assert!(start.refusal(Part::MissionResults, 2, 100).contains("not passed"));
    assert!(start.refusal(Part::StrangerResults, 1, 100).contains("not passed"));
    assert!(start.refusal(Part::MissionResults, 0, 101).contains("between 0 and 100"));
    assert!(start.refusal(Part::StrangerResults, rampage, 100).contains("follows its medal"));
    assert!(start.refusal(Part::Medals, 0, 3).contains("given one"));
    assert!(start.refusal(Part::Medals, 1, 0).contains("1 for bronze"));
}

#[test]
fn the_best_medal_of_the_three_characters_is_the_one_that_moves()
{
    let start = Marked::of(&fixture(SavedResults {
        lessons: vec![(0, "PSC_Landing", 1), (2, "PSC_Landing", 2)],
        rounds: vec![(0, 3, 3), (1, 3, 2), (2, 3, 1)],
        ..SavedResults::default()
    }));
    let lesson = |marked: &Marked, owner: &str| {
        return marked.int(&["PILOT_SCHOOL_SAVED_ARRAY", owner, "PSC_Landing", "eMedal"]);
    };
    // The second lesson, and the fourth round of the range.
    let marked = start.set(&[(Part::Medals, 6, 3), (Part::Medals, 20, 1)]);
    let owners = ["structPilotSchool_p0", "structPilotSchool_p1", "structPilotSchool_p2"];
    assert_eq!(owners.map(|owner| return lesson(&marked, owner)), [1, 0, 3]);
    let rounds = ["RANGE_SAVED_MICHAEL", "RANGE_SAVED_FRANKLIN", "RANGE_SAVED_TREVOR"].map(|owner| {
        let place = ["SHOOTING_RANGE_SAVED_ARRAY", owner, "SRANGE_ROUND_ARRAY", "SRANGE_ROUND3_MEDAL"];
        return marked.int(&place);
    });
    assert_eq!(rounds, [1, 1, 1]);
}

/// Group by group the percentage is what the game adds up: the weights of the
/// done entries, and the whole share of a complete group.
#[test]
fn the_percentage_follows_the_list()
{
    let mut done: Vec<&'static str> = items::MISSIONS.to_vec();
    done.extend(items::STRANGERS);
    let start = Marked::of(&Fixture { done, ..fixture(SavedResults::default()) });
    let marked = start.set(&[(Part::Friends, 0, 1), (Part::Friends, 1, 1), (Part::Friends, 2, 1)]);
    assert_eq!(marked.percentage().to_bits(), (55.0f32 + 10.0 + 1.5).to_bits());
    assert_eq!(marked.stat("PERCENT_STORY_MISSIONS"), 100);
    let marked = marked.set(&[(Part::Friends, 3, 1)]);
    assert_eq!(marked.percentage().to_bits(), 70.0f32.to_bits());
}

/// Items of every kind in a real save, turned the other way and back. Where
/// the game keeps no more than the item, the save has to be the same again to
/// the byte, which also shows that the figures worked out from the list are the
/// ones the game wrote. Reads the folder and install root named by the same
/// variables as the host's real-data tests.
#[test]
fn items_of_a_real_save_can_be_turned_and_turned_back()
{
    let saves = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_SAVES");
    let root = std::env::var_os("SA_MOD_MANAGER_REAL_GTA_V_ROOT");
    let (Some(saves), Some(root)) = (saves, root) else
    {
        eprintln!(
            "gta_v marks: skipped (set SA_MOD_MANAGER_REAL_GTA_V_SAVES and SA_MOD_MANAGER_REAL_GTA_V_ROOT)"
        );
        return;
    };
    let codecs = crate::GtaVCodecs::new();
    for entry in std::fs::read_dir(saves).expect("save folder").flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("SGTA5") || name.ends_with(".bak")
        {
            continue;
        }
        let file = std::fs::read(entry.path()).expect("save");
        let decoded = codecs
            .decrypt_save(std::path::Path::new(&root), &file)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        // The body is in the open now; the rest needs no key.
        let plain = &decoded[..file.len()];
        let start = Marked {
            decoded: decrypt_save_with_key(plain, &KEY).expect("a plain save"),
            origin: file.len() + TABLE_MARKER.len(),
        };
        // Every change writes the whole save anew, so the kinds are checked side by side.
        std::thread::scope(|scope| {
            for parts in Part::ALL.chunks(Part::ALL.len().div_ceil(6))
            {
                scope.spawn(|| parts.iter().for_each(|part| return turn_some_items(&name, &start, *part)));
            }
        });
    }
}

/// The first item of a kind, the last one, and three between them.
fn turn_some_items(name: &str, start: &Marked, part: Part)
{
    let last = part.layout().items - 1;
    let (mut turned, mut returned, mut stripped, mut refused) = (0, 0, 0, Vec::new());
    for item in [0, last / 4, last / 2, last - last / 4, last]
    {
        let held = start.value(part, item);
        let other = match part
        {
            Part::MissionResults | Part::StrangerResults => if held == 100 { 60 } else { 100 },
            Part::Medals => if held == 3 { 2 } else { 3 },
            Part::Places => if held == 1 { 2 } else { 1 },
            _ => i32::from(held == 0),
        };
        let marked = match start.try_set(&[(part, item, other)])
        {
            Ok(marked) => marked,
            Err(reason) =>
            {
                refused.push(reason);
                continue;
            }
        };
        assert_eq!(marked.value(part, item), other, "{name}: {part:?} {item}");
        turned += 1;
        if let Ok(back) = marked.try_set(&[(part, item, held)])
        {
            let is_same = back.save() == start.save();
            returned += usize::from(is_same);
            // A weapon that was carried comes back without what was fitted to it.
            stripped += usize::from(!is_same && part == Part::Weapons && held != 0);
        }
    }
    // A jump stays found, a place in a race and the spot of an event are gone,
    // and a medal is taken from every character who had it.
    let leaves_a_trace =
        matches!(part, Part::StuntJumps | Part::Hobbies | Part::RandomEvents | Part::Medals);
    assert!(returned + stripped == turned || leaves_a_trace, "{name}: {part:?}: {returned} of {turned}");
    refused.sort();
    refused.dedup();
    eprintln!("{name}: {part:?}: {turned} turned and turned back; refused: {refused:?}");
}
