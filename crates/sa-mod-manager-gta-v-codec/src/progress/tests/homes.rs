//! Where each character lives, from the houses that are open and their doors.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::*;

const HOMES: usize = 0x2fc4;

const MANSION: (&str, [f32; 3]) = ("doorhash_m_mansion_f_l", [-10.5, 20.0, 7.0]);
const TRAILER: (&str, [f32; 3]) = ("doorhash_t_trailer_cs", [300.0, 400.25, 8.0]);
const FIRST_HOUSE: (&str, [f32; 3]) = ("doorhash_f_house_sc_f", [51.0, -61.0, 9.0]);
const SECOND_HOUSE: (&str, [f32; 3]) = ("doorhash_f_house_vh_f", [70.0, 80.0, 10.0]);
const FLAT: (&str, [f32; 3]) = ("doorhash_t_apartment_vb", [-91.0, -100.0, 11.0]);
const CLUB: (&str, [f32; 3]) = ("doorhash_stripclub_f", [110.0, -120.0, 12.0]);
const DOORS: [(&str, [f32; 3]); 6] = [MANSION, TRAILER, FIRST_HOUSE, SECOND_HOUSE, FLAT, CLUB];

/// The homes of a save with these states of the houses.
fn homes(houses: &[i32], doors: &[(&'static str, [f32; 3])]) -> [Option<[f32; 2]>; 3]
{
    let table = Table::of(
        Fixture {
            results: Some(SavedResults { houses: houses.to_vec(), ..SavedResults::default() }),
            doors: doors.to_vec(),
            ..Fixture::default()
        }
        .save(),
    );
    return [0, 1, 2].map(|character| {
        let home = [0, 1].map(|axis| return f32::from_bits(table.u32(HOMES + (character * 2 + axis) * 4)));
        assert_eq!(home[0].is_nan(), home[1].is_nan(), "half a place");
        return (!home[0].is_nan()).then_some(home);
    });
}

fn at(door: (&str, [f32; 3])) -> Option<[f32; 2]>
{
    return Some([door.1[0], door.1[1]]);
}

#[test]
fn each_lives_in_the_house_that_is_open_and_on_the_map()
{
    // 2 is a house not opened yet, 1 one that is open but no longer on the map.
    assert_eq!(homes(&[3, 2, 1, 3, 2, 0, 3], &DOORS), [at(MANSION), at(SECOND_HOUSE), at(FLAT)]);
    assert_eq!(homes(&[2, 2, 2, 2, 2, 3, 2], &DOORS), [None, at(FIRST_HOUSE), None]);
}

#[test]
fn michael_lives_in_the_trailer_while_he_is_kept_out_of_the_city()
{
    assert_eq!(homes(&[0, 3, 3, 0, 0, 0, 3], &DOORS), [at(TRAILER), at(SECOND_HOUSE), at(TRAILER)]);
}

#[test]
fn of_two_homes_the_one_of_later_in_the_story_counts()
{
    assert_eq!(homes(&[3, 0, 3, 0, 3, 0, 3], &DOORS), [at(MANSION), at(SECOND_HOUSE), at(CLUB)]);
}

#[test]
fn without_the_door_or_the_houses_there_is_no_home()
{
    assert_eq!(homes(&[3, 2, 2, 2, 2, 3, 2], &[FIRST_HOUSE]), [None, at(FIRST_HOUSE), None]);
    assert_eq!(homes(&[3, 2, 3, 2, 2, 3, 2], &[]), [None; 3]);
    assert_eq!(homes(&[], &DOORS), [None; 3]);
}
