use super::*;
use crate::made_up::MadeUp;
use sa_mod_manager_machine_code::Width;

fn place(text: &str) -> Place
{
    return Place::parse(text).expect(text);
}

#[test]
fn a_place_is_written_as_it_is_read()
{
    for text in [
        "0xB7CE50",
        "game.exe+0x1234",
        "main+0x10",
        "[main+0x10]+0x14",
        "[[game.exe+0x77CD98]+0x14]-0x8",
        "[[health]]+0x4",
        "\"my game.exe\"+0x20",
        "\"game-one.exe\"",
    ]
    {
        assert_eq!(place(text).to_string(), text);
    }
    assert_eq!(place("00B7CE50"), Place::fixed(0xB7_CE50));
    assert_eq!(place("B7CE50+8"), Place::fixed(0xB7_CE58));
    assert_eq!(place(" game.exe + 10 - 4 "), place("game.exe+0xC"));
    assert_eq!(place("[game.exe+10]"), Place { start: Start::Module("game.exe".to_string()), offset: 0x10, steps: vec![0] });
}

#[test]
fn what_is_no_place_is_refused_in_words()
{
    for (text, why) in [("", "empty"), ("[game.exe+10", "brackets"), ("game.exe+10]", "brackets"), ("[game.exe]14", "`+` or `-`"), ("\"game.exe\"+zz", "no number")]
    {
        let refused = Place::parse(text).expect_err(text);
        assert!(refused.contains(why), "{text}: {refused}");
    }
}

#[test]
fn a_place_is_found_through_its_pointers()
{
    for width in [Width::Bits32, Width::Bits64]
    {
        let game = MadeUp::game(width);
        let pointer = |at: u64| return at.to_le_bytes()[..width.pointer_bytes()].to_vec();
        game.put(0x40_0100, &pointer(0x100_0200));
        game.put(0x100_0214, &pointer(0x100_0800));
        let names = Names::from([("player".to_string(), 0x40_0100)]);
        let find = |text: &str| return place(text).find(&game, &names);
        assert_eq!(find("game.exe+100"), Some(0x40_0100));
        assert_eq!(find("GAME.EXE+100"), Some(0x40_0100));
        assert_eq!(find("[main+100]+14"), Some(0x100_0214));
        assert_eq!(find("[[main+100]+14]+30"), Some(0x100_0830));
        assert_eq!(find("[[player]+14]+30"), Some(0x100_0830));
        assert_eq!(find("[main+104]+14"), None, "a pointer that is not set");
        assert_eq!(find("other.dll+1"), None);
        assert_eq!(find("nobody"), None);
        assert_eq!(Place::of(&game, 0x40_0100).to_string(), "main+0x100");
        assert_eq!(Place::of(&game, 0x100_0000).to_string(), "0x1000000");
    }
}
