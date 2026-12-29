use super::{factor, set_factor, take_clocks};
use crate::made_up::MadeUp;
use crate::space::Space;
use sa_mod_manager_machine_code::Width;

const BASE: u64 = 0x40_0000;
/// The first entries of the two libraries.
const ENTRIES: [u64; 2] = [BASE + 0x500, BASE + 0x540];
const REAL: [u64; 3] = [0x7700_1000, 0x7700_2000, 0x7600_3000];

/// A program that asks for two clocks of one library, one of another, and for something else.
fn program(width: Width) -> MadeUp
{
    let game = MadeUp::game(width);
    let step = if width == Width::Bits64 { 8 } else { 4 };
    let word = |at: u64, value: u64| game.put(at, &value.to_le_bytes()[..step as usize]);
    let short = |at: u64, value: u32| game.put(at, &value.to_le_bytes());
    short(BASE + 0x3C, 0x80);
    short(BASE + 0x80 + 0x18 + if step == 8 { 0x70 } else { 0x60 } + 8, 0x200);
    for (index, (names, entries)) in [(0x300, 0x500), (0x340, 0x540)].into_iter().enumerate()
    {
        short(BASE + 0x200 + 20 * index as u64, names);
        short(BASE + 0x200 + 20 * index as u64 + 0x10, entries);
    }
    let by_number = if step == 8 { 1 << 63 } else { 1 << 31 };
    for (index, name) in [0x600, 0x640, by_number | 7, 0x680].into_iter().enumerate()
    {
        word(BASE + 0x300 + step * index as u64, name);
    }
    word(BASE + 0x340, 0x6C0);
    for (at, name) in [(0x602, "QueryPerformanceCounter"), (0x642, "GetTickCount"), (0x682, "Sleep"), (0x6C2, "timeGetTime")]
    {
        game.put(BASE + at, name.as_bytes());
    }
    for (index, leads_to) in [REAL[0], REAL[1], 0x7700_9000, 0x7700_8000].into_iter().enumerate()
    {
        word(ENTRIES[0] + step * index as u64, leads_to);
    }
    word(ENTRIES[1], REAL[2]);
    return game;
}

#[test]
fn only_the_clocks_are_led_elsewhere()
{
    for width in [Width::Bits32, Width::Bits64]
    {
        let game = program(width);
        let step = if width == Width::Bits64 { 8 } else { 4 };
        let taken = take_clocks(&game, game.modules()).expect("three clocks");
        let code = *taken.reserved.values().next().expect("room for the code");
        let is_ours = |at: u64| return game.pointer(at).is_some_and(|to| return to > code && to < code + 0x1000);
        assert!(is_ours(ENTRIES[0]) && is_ours(ENTRIES[0] + step) && is_ours(ENTRIES[1]), "{width:?}");
        assert_eq!(game.pointer(ENTRIES[0] + 2 * step), Some(0x7700_9000), "{width:?}: an entry without a name");
        assert_eq!(game.pointer(ENTRIES[0] + 3 * step), Some(0x7700_8000), "{width:?}: what is no clock");
        let kept = game.bytes(code, 0x100).expect("the code");
        for real in REAL
        {
            assert!(kept.windows(4).any(|bytes| return bytes == (real as u32).to_le_bytes()), "{width:?}: the real clock is still asked");
        }
    }
}

#[test]
fn the_speed_is_kept_in_the_program_and_can_be_read_back()
{
    let game = program(Width::Bits32);
    let taken = take_clocks(&game, game.modules()).expect("three clocks");
    let near = |wanted: f64| return factor(&game, &taken).is_some_and(|now| return (now - wanted).abs() < 0.001);
    assert!(near(1.0));
    set_factor(&game, &taken, 2.5).expect("in reach");
    assert!(near(2.5));
    for wrong in [0.0, -1.0, 1000.0, f64::NAN]
    {
        assert!(set_factor(&game, &taken, wrong).is_err(), "{wrong}");
    }
    assert!(near(2.5));
}

#[test]
fn a_program_without_a_known_clock_is_left_as_it_is()
{
    let game = MadeUp::game(Width::Bits64);
    let before = game.stretch_count();
    assert!(take_clocks(&game, game.modules()).is_err());
    assert_eq!(game.stretch_count(), before);
}
