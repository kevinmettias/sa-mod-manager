use super::*;
use crate::values::parse_typed;

fn query(text: &str) -> Query
{
    let (kind, value) = parse_typed(text).expect(text);
    return Query::of(kind, &value).expect(text);
}

fn places(bytes: &[u8], text: &str) -> Vec<u64>
{
    return find_all(&bytes, 0..bytes.end(), &query(text), SearchOptions::default()).iter().map(|found| return found.at).collect();
}

#[test]
fn a_pattern_may_leave_bytes_and_halves_of_bytes_open()
{
    let bytes = [0x8B, 0x45, 0x08, 0x8B, 0x4D, 0x0C, 0x8B, 0x45];
    assert_eq!(places(&bytes, "8B"), [0, 3, 6]);
    assert_eq!(places(&bytes, "8B ?? 0?"), [0, 3]);
    assert_eq!(places(&bytes, "8B 4? ?C"), [3]);
    assert_eq!(places(&bytes, "?? 45"), [0, 6]);
    assert_eq!(places(&bytes, "8b4508"), [0]);
    assert_eq!(places(&bytes, "\\x4D\\x0C"), [4]);
    assert_eq!(places(&bytes, "8B 45 08 8B 4D 0C 8B 45 00"), [] as [u64; 0]);
}

#[test]
fn a_pattern_is_written_as_it_is_read()
{
    for text in ["DE AD ?? 4? ?F", "00", ""]
    {
        assert_eq!(BytePattern::parse(text).expect(text).to_string(), text);
    }
    assert!(BytePattern::parse("DEA").expect_err("half a byte").contains("half a byte"));
    assert!(BytePattern::parse("GG").is_err());
}

#[test]
fn text_and_numbers_are_found()
{
    let bytes = b"\0\0Grove Street\0GROVE\x00\x00\x80\x3F\x00\x00\xC0\x3F";
    assert_eq!(places(bytes, "text:Grove"), [2]);
    let any_case = Query::text_in_any_case(TextKind::Utf8, "gROVE").expect("a text");
    let found = find_all(&bytes.as_slice(), 0..bytes.as_slice().end(), &any_case, SearchOptions::default());
    assert_eq!(found, [Match { at: 2, length: 5 }, Match { at: 15, length: 5 }]);
    assert_eq!(places(bytes, "f32:1.5"), [24]);
    let aligned = SearchOptions { alignment: 4, ..SearchOptions::default() };
    let between = find_all(&bytes.as_slice(), 0..28, &query("f32:0.9..1.6"), aligned);
    assert_eq!(between.iter().map(|found| return found.at).collect::<Vec<_>>(), [20, 24]);
    assert!(Query::of(ValueKind::Bytes, "").is_err());
}

#[test]
fn a_match_across_two_windows_is_found_once()
{
    let mut bytes = vec![0x11_u8; WINDOW * 2 + 50];
    let first = WINDOW - 2;
    let second = WINDOW * 2 - 1;
    for start in [first, second]
    {
        bytes.splice(start..start + 4, [0xDE, 0xAD, 0xBE, 0xEF]);
    }
    assert_eq!(places(&bytes, "DE AD BE EF"), [wide(first), wide(second)]);
    assert_eq!(find_next(&bytes, wide(first + 1), &query("DEADBEEF")).map(|found| return found.at), Some(wide(second)));
    assert_eq!(find_previous(&bytes, wide(second), &query("DEADBEEF")).map(|found| return found.at), Some(wide(first)));
    assert_eq!(find_previous(&bytes, wide(first), &query("DEADBEEF")), None);
}

#[test]
fn matches_overlap_only_when_they_may()
{
    let bytes = [7_u8; 9];
    assert_eq!(places(&bytes, "07 07 07").len(), 7);
    let apart = SearchOptions { may_overlap: false, ..SearchOptions::default() };
    let found = find_all(&bytes.as_slice(), 0..9, &query("07 07 07"), apart);
    assert_eq!(found.iter().map(|found| return found.at).collect::<Vec<_>>(), [0, 3, 6]);
    let two = SearchOptions { limit: 2, ..SearchOptions::default() };
    assert_eq!(find_all(&bytes.as_slice(), 0..9, &query("07"), two).len(), 2);
}

#[test]
fn what_a_pattern_leaves_open_stays_when_it_is_laid_over_bytes()
{
    let pattern = BytePattern::parse("90 ?? 1?").expect("a pattern");
    assert_eq!(pattern.laid_over(&[0xAA, 0xBB, 0xCC]), [0x90, 0xBB, 0x1C]);
}

fn matches_of(bytes: &[u8], text: &str) -> Vec<(u64, usize)>
{
    let query = Query::Expression(Expression::parse(text, false).expect("an expression"));
    let options = SearchOptions { may_overlap: false, ..SearchOptions::default() };
    let bytes = bytes.to_vec();
    return find_all(&bytes, 0..bytes.end(), &query, options).iter().map(|found| return (found.at, found.length)).collect();
}

#[test]
fn an_expression_finds_matches_of_any_length()
{
    assert_eq!(matches_of(b"\x01CJ\0\xFFSmoke\0ab", r"[A-Z][A-Za-z]+\x00"), [(1, 3), (5, 6)]);
    assert_eq!(matches_of(b"a\n\xFFb", r"a..b"), [(0, 4)], "any byte is one, also a new line");
    assert!(Expression::parse("(", false).is_err());
    assert!(Expression::parse("a*", false).is_err(), "it would match everywhere");
    assert!(Expression::parse("GROVE", true).expect("an expression").first_in(b"a grove", 0).is_some());
}

#[test]
fn an_expression_finds_a_match_whole_where_two_windows_meet()
{
    let mut bytes = vec![0u8; WINDOW + 5000];
    bytes[WINDOW - 3..WINDOW + 3].copy_from_slice(b"abcdef");
    bytes[WINDOW - 4090..WINDOW - 4086].copy_from_slice(b"abcd");
    bytes[WINDOW + 4990..WINDOW + 4992].copy_from_slice(b"xy");
    let at = |place: usize| return u64::try_from(place).expect("a place");
    assert_eq!(matches_of(&bytes, "[a-z]+"), [(at(WINDOW - 4090), 4), (at(WINDOW - 3), 6), (at(WINDOW + 4990), 2)]);
}
