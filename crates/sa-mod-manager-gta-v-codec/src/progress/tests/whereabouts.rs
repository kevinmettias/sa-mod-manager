//! Where each character was last, who is played, and the clock.

use super::fixture::Fixture;
use super::saved_results::SavedResults;
use super::*;
use crate::{decrypt_save_with_key, encrypt_save_with_key};

const PLACES_COUNT: usize = 0x2cfc;
const CHARACTER: usize = 0x2d00;
const HOUR: usize = 0x2d04;
const MINUTE: usize = 0x2d08;
const PLACES: usize = 0x2d54;

impl Table
{
    fn place(&self, character: usize) -> [f32; 3]
    {
        return [0, 1, 2].map(|axis| {
            return f32::from_bits(self.u32(PLACES + (character * 3 + axis) * 4));
        });
    }
}

#[test]
fn a_character_whose_place_is_not_known_has_none()
{
    let fixture = Fixture {
        results: Some(SavedResults {
            places: [[0.0; 3], [-12.5, 640.25, 31.0], [0.0, 7.0, 0.0]],
            kept: vec![("PP_CURRENT_PED", 1)],
            ..SavedResults::default()
        }),
        clock: Some([23, 5]),
        ..Fixture::default()
    };
    let table = Table::of(fixture.save());
    assert_eq!(table.u32(PLACES_COUNT), 3);
    assert_eq!(table.i32(CHARACTER), 1);
    assert!(table.place(0).iter().all(|coordinate| return coordinate.is_nan()));
    assert_eq!(table.place(1).map(f32::to_bits), [-12.5f32, 640.25, 31.0].map(f32::to_bits));
    assert_eq!(table.place(2).map(f32::to_bits), [0.0f32, 7.0, 0.0].map(f32::to_bits));
    assert_eq!([table.i32(HOUR), table.i32(MINUTE)], [23, 5]);

    let bare = Table::of(Fixture::default().save());
    assert_eq!(bare.u32(PLACES_COUNT), 0);
    assert_eq!([bare.i32(CHARACTER), bare.i32(HOUR), bare.i32(MINUTE)], [-1; 3]);
    assert!(bare.place(1).iter().all(|coordinate| return coordinate.is_nan()));
}

#[test]
fn the_table_says_where_the_uncovered_squares_of_the_map_are()
{
    let squares = vec![0, 170, 255, 90];
    let save = Fixture { uncovered: squares.clone(), ..Fixture::default() }.save();
    let table = Table::of(save.clone());
    assert_eq!(table.u32(super::super::table::UNCOVERED_AT + 4), 4);
    // 515 parts of 255 are two whole squares and a bit.
    assert_eq!(table.u32(super::super::table::UNCOVERED_AT + 8), 2);
    let back = usize::try_from(table.i32(super::super::table::UNCOVERED_AT).unsigned_abs()).expect("a place");
    let decoded = decrypt_save_with_key(&save, &[0u8; 32]).expect("a plain save");
    let at = table.origin - back;
    assert_eq!(decoded.get(at..at + 4), Some(squares.as_slice()));

    let bare = Table::of(Fixture::default().save());
    let none = [0, 4, 8].map(|after| return bare.u32(super::super::table::UNCOVERED_AT + after));
    assert_eq!(none, [0; 3]);
}

#[test]
fn the_clock_can_be_set_and_only_to_a_time_of_day()
{
    let key = [0u8; 32];
    let fixture = Fixture {
        results: Some(SavedResults::default()),
        clock: Some([23, 5]),
        ..Fixture::default()
    };
    let decoded = decrypt_save_with_key(&fixture.save(), &key).expect("a plain save");
    let at = Table::of(fixture.save()).origin;
    let set = |hour: u32| {
        let mut changed = decoded.clone();
        changed[at + HOUR..at + HOUR + 4].copy_from_slice(&hour.to_be_bytes());
        return encrypt_save_with_key(&changed, &key);
    };
    let written = set(7).expect("encodes");
    let expected = Fixture { clock: Some([7, 5]), ..fixture };
    assert_eq!(written, expected.save());
    assert!(set(24).expect_err("refused").to_string().contains("between 0 and 23"));
}
