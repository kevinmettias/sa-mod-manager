//! What achievements ask for beside the story: the Director Mode, the time in
//! first person, and weapons with every part.

use super::fixture::Fixture;
use super::saved_results::{Carried, SavedResults};
use super::*;
use crate::jooat::stat_hash;

const COUNTS_AT: usize = 0x3010;
const SCENES_AT: usize = 0x3034;
const FIRST_PERSON_AT: usize = 0x3038;
const COMPLETE_WEAPONS_AT: usize = 0x303c;
const STORY_ACTORS: Section = Section { index: 3, at: 0x3040, count: 27 };
const CREW: Section = Section { index: 4, at: 0x305b, count: 13 };
const SPECIAL_ACTORS: Section = Section { index: 5, at: 0x3068, count: 12 };
const ANIMALS: Section = Section { index: 6, at: 0x3074, count: 22 };
const PLACES: Section = Section { index: 7, at: 0x308a, count: 27 };
const ONLINE_ACTOR: Section = Section { index: 8, at: 0x30a5, count: 1 };

fn table(results: SavedResults) -> Table
{
    return Table::of(Fixture { results: Some(results), ..Fixture::default() }.save());
}

fn count(table: &Table, part: &Section) -> usize
{
    return usize::try_from(table.u32(COUNTS_AT + part.index * 4)).expect("a small count");
}

/// The items of a part that are done, by their place in it.
fn done(table: &Table, part: &Section) -> Vec<usize>
{
    assert_eq!(count(table, part), part.count);
    let at = table.origin + part.at;
    return (0..part.count).filter(|item| return table.save[at + item] == 1).collect();
}

#[test]
fn every_actor_animal_and_place_has_its_own_bit()
{
    let table = table(SavedResults {
        kept: vec![
            // Bit 15 is an actor nobody can unlock, so Maude is the sixteenth.
            ("BitsetCharacterStoryUnlock", 1 | 1 << 15 | 1 << 16 | 1 << 27),
            ("BitsetCharacterHeistUnlock", 1 << 9 | 1 << 12),
            // Bit 9 is the mime, so Pamela Drake is the tenth.
            ("BitsetCharacterSpecialUnlock", 1 << 1 | 1 << 9 | 1 << 10),
            ("BitsetCharacterAnimalUnlock", 1 << 20 | 1 << 21),
            // The game sets the first two bits and the last one by itself.
            ("BitsetTravelLocationRevealed", 0b11 | 1 << 2 | 1 << 28 | 1 << 29),
            ("DirMode_LaunchCount", 7),
        ],
        ..SavedResults::default()
    });
    assert_eq!(table.i32(SCENES_AT), 7);
    assert_eq!(done(&table, &STORY_ACTORS), [0, 15, 26]);
    assert_eq!(done(&table, &CREW), [9, 12]);
    assert_eq!(done(&table, &SPECIAL_ACTORS), [1, 9]);
    assert_eq!(done(&table, &ANIMALS), [20, 21]);
    assert_eq!(done(&table, &PLACES), [0, 26]);
}

/// Only the last ten actors are noted, so an Online character who is not among
/// them was surely never played while that list has room.
#[test]
fn an_online_character_is_unknown_once_the_list_of_actors_is_full()
{
    let played = |actors: Vec<(usize, i32, i32)>| return table(SavedResults { actors, ..SavedResults::default() });
    assert!(done(&played(Vec::new()), &ONLINE_ACTOR).is_empty());
    assert_eq!(done(&played(vec![(10, 280, 5), (13, 329, 6)]), &ONLINE_ACTOR), [0]);
    // The shortlist says who was chosen, not who was played.
    assert!(done(&played(vec![(2, 328, 6)]), &ONLINE_ACTOR).is_empty());
    let full = (10..20).map(|place| return (place, 280, 5)).collect();
    assert_eq!(count(&played(full), &ONLINE_ACTOR), 0);
}

#[test]
fn the_time_in_first_person_is_told_in_seconds()
{
    let wide_stats = vec![("FIRST_PERSON_CAM_TIME", 4_666_420), ("THIRD_PERSON_CAM_TIME", 84_681_447)];
    let table = Table::of(Fixture { wide_stats, ..Fixture::default() }.save());
    assert_eq!(table.i32(FIRST_PERSON_AT), 4666);
}

/// The gun shop asks for the largest magazine and scope, everything else there is,
/// and a colour other than the first or a finish.
#[test]
fn a_weapon_is_complete_with_every_part_and_a_colour()
{
    let complete = |slots: &[(usize, &str, i32, i32)]| {
        let slots = slots
            .iter()
            .map(|(slot, name, parts, tint)| return (1, *slot, [stat_hash(name).cast_signed(), 9, *parts, *tint, -1]))
            .collect();
        let carried = Some(Carried { slots, ..Carried::default() });
        return table(SavedResults { carried, ..SavedResults::default() }).i32(COMPLETE_WEAPONS_AT);
    };
    assert_eq!(complete(&[(8, "weapon_pistol", 0b1_1100, 0)]), 0, "no colour");
    assert_eq!(complete(&[(8, "weapon_pistol", 0b1_1100, 3)]), 1);
    assert_eq!(complete(&[(8, "weapon_pistol", 0b11_1100, 0)]), 1, "a finish");
    assert_eq!(complete(&[(12, "weapon_smg", 0b111_0100, 2)]), 0, "not the largest magazine");
    assert_eq!(complete(&[(12, "weapon_smg", 0b111_1000, 2), (13, "weapon_assaultrifle", 0b1111_1000, 1)]), 2);
    assert_eq!(complete(&[(4, "weapon_bat", 0, 0)]), 0, "nothing can be fitted to it");
}

#[test]
fn a_save_without_the_records_has_no_items()
{
    let empty = Table::of(Fixture { results: None, wide_stats: Vec::new(), ..Fixture::default() }.save());
    assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(|part| return empty.u32(COUNTS_AT + part * 4)), [0; 9]);
    let older = table(SavedResults { without: Some("DIRECTOR_SAVED_STRUCT"), ..SavedResults::default() });
    for part in [STORY_ACTORS, CREW, SPECIAL_ACTORS, ANIMALS, PLACES, ONLINE_ACTOR]
    {
        assert_eq!(count(&older, &part), 0);
    }
}
