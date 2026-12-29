use super::{Hotkey, KeysDown};

fn key(text: &str) -> Hotkey
{
    return Hotkey::parse(text).expect("a key");
}

#[test]
fn a_key_is_read_and_written_the_same_way()
{
    for text in ["F5", "Num1", "Num+", "Ctrl+Num+", "Ctrl+Shift+K", "Alt+7", "PageDown"]
    {
        assert_eq!(key(text).to_string(), text);
    }
    assert_eq!(key("ctrl + shift + f5"), key("Ctrl+Shift+F5"));
}

#[test]
fn what_is_no_key_or_is_typed_all_the_time_is_refused()
{
    for text in ["", "+", "Ctrl+", "F13", "K", "Shift+K", "7", "Win+K", "Ctrl+KK"]
    {
        assert!(Hotkey::parse(text).is_err(), "{text}");
    }
}

#[test]
fn a_key_that_is_held_down_counts_once()
{
    let mut keys = KeysDown::default();
    let both = [key("F5"), key("F6")];
    assert_eq!(keys.pressed(both, |key| return key.code == 0x74), [key("F5")]);
    assert_eq!(keys.pressed(both, |_| return true), [key("F6")], "the first is still held");
    assert!(keys.pressed(both, |_| return false).is_empty());
    assert_eq!(keys.pressed(both, |key| return key.code == 0x74), [key("F5")], "it was let go in between");
}
