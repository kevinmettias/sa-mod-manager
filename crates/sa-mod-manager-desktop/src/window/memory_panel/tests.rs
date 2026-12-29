use crate::live_memory::table::Entry;
use crate::workspace::game_memory::OwnTable;
use crate::workspace::game_memory::kept::keep_own_table;
use std::time::{Duration, Instant};
use super::*;

#[test]
fn what_is_typed_becomes_a_search_of_its_kind()
{
    let number = ValueKind::parse("i32").expect("a kind");
    assert!(matches!(sought(number, ">5"), Ok((Sought::Number(_), _))));
    let text = ValueKind::parse("text").expect("a kind");
    assert!(matches!(sought(text, "Grove"), Ok((Sought::Pattern(_), Condition::Unknown))));
    assert!(sought(ValueKind::Bytes, "zz").is_err());
}

#[test]
fn a_game_that_does_not_run_is_said_to_be_so_and_its_own_table_is_shown()
{
    let root = crate::test_support::test_fixture_root("memory-panel-not-running");
    std::fs::create_dir_all(&root).expect("a folder");
    let mut own = OwnTable::default();
    let id = own.put(Entry { name: "Gold".to_string(), at: Some("main+10".to_string()), kind: Some("i32".to_string()), ..Entry::default() }).expect("an entry");
    own.set_key(&id, Some("Num1")).expect("a key");
    keep_own_table(&root, &own).expect("the table is kept");
    let context = egui::Context::default();
    let mut panel = MemoryPanelState::default();
    let begun = Instant::now();
    loop
    {
        assert!(panel.follow(&context, &root).is_none());
        if panel.shown().connection == Connection::NotRunning
        {
            break;
        }
        assert!(begun.elapsed() < Duration::from_secs(20), "nothing was said about the game");
        std::thread::sleep(Duration::from_millis(20));
    }
    // As soon as it is said how the game stands, the table is there too.
    let rows = panel.shown().rows;
    let rows: Vec<_> = rows.iter().map(|row| return (row.entry.name.as_str(), row.key.as_deref(), row.is_own)).collect();
    assert_eq!(rows, [("Gold", Some("Num1"), true)]);
}

#[test]
fn several_values_with_their_kinds_are_a_group()
{
    let is_group = |text: &str| return MemoryPanelState { search_text: text.to_string(), ..MemoryPanelState::default() }.is_group_typed();
    assert!(is_group("i32:100 f32:50") && is_group("  i32:100   f32:0.5..1  i32:350 "));
    for one in ["100", "i32:100", "100 50", "i32:100 50", "up:5", ""]
    {
        assert!(!is_group(one), "{one}");
    }
}

#[test]
fn what_an_instruction_works_on_is_listed_with_the_thing_it_is_a_part_of()
{
    use crate::live_memory::system::used_places::UsedPlace;
    let place = |at: u64, begins: Option<u64>| return UsedPlace { at, count: 12, value: "95.5".to_string(), begins, registers: vec![("esi".to_string(), 0x100_0000)] };
    let used = UsedPlaces { instruction: "fsub dword ptr [esi+0x540]".to_string(), offset: Some(0x540), places: vec![place(0x100_0540, Some(0x100_0000)), place(0x40_0010, None)] };
    let lines = used_lines(&used, &|at| return format!("game+{at:X}"));
    let [head, first, second] = lines.as_slice() else { panic!("three lines") };
    assert_eq!(head.text, "fsub dword ptr [esi+0x540]   worked on 2 of them");
    assert_eq!((first.text.trim(), first.hint.as_str(), first.leads_to), ("12×  game+1000540  95.5   thing at 1000000", "esi = 1000000", Some(0x100_0000)));
    assert_eq!((second.text.trim(), second.leads_to), ("12×  game+400010  95.5", Some(0x40_0010)));
}
