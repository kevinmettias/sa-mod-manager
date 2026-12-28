//! Tests of both forms of `KeyValues`, and of files that are broken.

use super::*;
use crate::test_files::{binary, table, text};

#[test]
fn the_text_form_reads_tables_whatever_the_case_of_their_keys()
{
    let read = read_text("\"Outer\"\n{\n// a note\n\"Path\" \"C:\\\\Games\" [$WIN32]\n\"Inner\" { \"count\" \"12\" }\n}\n").expect("a file");
    let outer = read.table("OUTER").expect("the table");
    assert_eq!(outer.text("path"), Some("C:\\Games"));
    assert_eq!(read.at(&["outer", "inner"]).and_then(|inner| return inner.number("Count")), Some(12));
    assert_eq!(outer.tables().count(), 1);
}

#[test]
fn both_forms_refuse_what_is_broken_and_do_not_fall_over()
{
    for wrong in ["\"a\" {", "\"a\"", "}", "{ }", "\"a\" { \"b\" \"c\" } }", "\"a"]
    {
        assert!(read_text(wrong).is_err(), "{wrong}");
    }
    let deep = "\"a\" {".repeat(100_000);
    assert!(read_text(&deep).is_err());
    assert!(read_binary(&[0, b'a', 0].repeat(100_000), Keys::InPlace).is_err());
    let whole = binary(&vec![("a", table(vec![("b", text("c")), ("d", Value::Wide(5)), ("e", Value::Bits(6))]))]);
    for length in 1..whole.len().saturating_sub(1)
    {
        assert!(read_binary(whole.get(..length).expect("a part"), Keys::InPlace).is_err(), "{length} bytes of {}", whole.len());
    }
    assert!(read_binary(&[99, b'a', 0], Keys::InPlace).is_err(), "a kind nobody knows");
}

#[test]
fn the_binary_form_reads_every_kind_and_keys_from_a_list()
{
    let pairs = vec![
        ("text", text("word")),
        ("bits", Value::Bits(u32::MAX)),
        ("real", Value::Real(0.5)),
        ("wide", Value::Wide(u64::MAX)),
        ("table", table(vec![("one", Value::Bits(1))])),
    ];
    let read = read_binary(&binary(&pairs), Keys::InPlace).expect("its own form");
    let expected: Vec<(&str, &Value)> = pairs.iter().map(|(key, value)| return (*key, value)).collect();
    assert_eq!(read.iter().collect::<Vec<_>>(), expected);
    let names = ["first".to_string(), "second".to_string()];
    let listed = [2, 1, 0, 0, 0, 9, 0, 0, 0, 8];
    let read = read_binary(&listed, Keys::Listed(&names)).expect("keys from the list");
    assert_eq!(read.number("second"), Some(9));
    assert!(read_binary(&[2, 5, 0, 0, 0, 9, 0, 0, 0, 8], Keys::Listed(&names)).is_err());
}
