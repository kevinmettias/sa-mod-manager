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
    assert!(panel.shown().rows.is_empty());
}
