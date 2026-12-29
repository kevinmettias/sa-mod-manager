use super::*;
use crate::test_support::test_fixture_root;

fn opened(name: &str, bytes: &[u8]) -> (BytesPanelState, PathBuf)
{
    let path = test_fixture_root(name).join("some.bin");
    std::fs::write(&path, bytes).expect("the file");
    let mut panel = BytesPanelState::default();
    panel.open(&path).expect("opened");
    return (panel, path);
}

fn content(panel: &BytesPanelState) -> Vec<u8>
{
    let document = &panel.open.as_ref().expect("a file").file.document;
    return document.bytes_up_to(0, 1000);
}

#[test]
fn two_digits_make_a_byte_and_the_first_is_seen_at_once()
{
    let (mut panel, _) = opened("bytes-typing", &[0x11, 0x22, 0x33]);
    panel.go_to(1, 1);
    panel.type_digit(0xA).expect("typed");
    assert_eq!((content(&panel), panel.cursor), (vec![0x11, 0xA2, 0x33], 1));
    panel.type_digit(0xB).expect("typed");
    assert_eq!((content(&panel), panel.cursor), (vec![0x11, 0xAB, 0x33], 2));
    panel.undo();
    panel.undo();
    assert_eq!(content(&panel), [0x11, 0x22, 0x33]);
}

#[test]
fn bytes_are_put_in_between_and_taken_out_only_when_that_is_switched_on()
{
    let (mut panel, _) = opened("bytes-inserting", b"abc");
    panel.go_to(1, 2);
    panel.remove_marked().expect("nothing happens");
    assert_eq!(content(&panel), b"abc");
    panel.is_inserting = true;
    panel.remove_marked().expect("taken out");
    assert_eq!(content(&panel), b"a");
    panel.step(5, false);
    assert_eq!(panel.cursor, 1, "right behind the last byte");
    panel.type_byte(b'z').expect("typed");
    assert_eq!(content(&panel), b"az");
}

#[test]
fn what_is_found_is_gone_through_and_round_at_the_end()
{
    let (mut panel, _) = opened("bytes-finding", b"ab__AB__ab");
    panel.search = "ab".to_string();
    panel.search_kind = "text".to_string();
    panel.find().expect("found");
    assert_eq!((panel.found.len(), panel.cursor, panel.marked()), (3, 4, 4..6));
    panel.go_to_found(true);
    panel.go_to_found(true);
    assert_eq!(panel.cursor, 0);
    panel.go_to_found(false);
    assert_eq!(panel.cursor, 8);
    panel.search_kind = "i33".to_string();
    assert!(panel.find().is_err());
}

#[test]
fn a_place_is_asked_for_in_hex_or_from_here()
{
    let (mut panel, _) = opened("bytes-going", &[0; 64]);
    for (asked, cursor) in [("10", 0x10), ("+8", 0x18), ("-0x10", 8), ("0n32", 32)]
    {
        panel.goto = asked.to_string();
        panel.go_where_asked().expect("a place");
        assert_eq!(panel.cursor, cursor, "{asked}");
    }
    panel.goto = "40".to_string();
    assert!(panel.go_where_asked().is_err(), "behind the end");
}

#[test]
fn an_edit_is_written_and_taken_back_on_the_disk()
{
    let (mut panel, path) = opened("bytes-writing", b"before");
    panel.put(b"AFT").expect("put");
    assert!(panel.has_unwritten());
    panel.write().expect("written");
    assert!(!panel.has_unwritten());
    assert_eq!(std::fs::read(&path).expect("the file"), b"AFTore");
    panel.take_back().expect("taken back");
    assert_eq!((std::fs::read(&path).expect("the file"), content(&panel)), (b"before".to_vec(), b"before".to_vec()));
}

#[test]
fn another_file_is_compared_with_this_one()
{
    let (mut panel, path) = opened("bytes-comparing", b"one two");
    let other = path.with_file_name("other.bin");
    std::fs::write(&other, b"one TWO").expect("the other file");
    panel.compare_with(&other).expect("compared");
    let compared = panel.open.as_ref().and_then(|open| return open.compared.as_ref()).expect("beside it");
    assert_eq!(compared.differences.len(), 1);
    assert_eq!(compared.differences.first().map(|difference| return difference.first.clone()), Some(4..7));
}
