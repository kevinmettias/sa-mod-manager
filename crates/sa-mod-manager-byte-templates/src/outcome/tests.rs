use super::*;
use crate::trials::{found_pattern, found_template};
use std::time::{Duration, Instant};

fn names_at(outcome: &Outcome, at: u64) -> String
{
    return outcome.field_at(at).iter().map(|field| return field.name.as_str()).collect::<Vec<_>>().join("/");
}

const BYTES: [u8; 32] = [8, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31];

#[test]
fn every_field_comes_before_what_is_in_it()
{
    let outcome = found_pattern("struct In { u8 x; }; struct Out { In a; In b[2]; }; Out out @ 0; u8 last @ 9;", &BYTES);
    let walked: Vec<(usize, &str)> = outcome.walk().map(|walked| return (walked.depth, walked.field.name.as_str())).collect();
    assert_eq!(walked, [(0, "out"), (1, "a"), (2, "x"), (1, "b"), (2, "[0]"), (3, "x"), (2, "[1]"), (3, "x"), (0, "last")]);
}

#[test]
fn a_byte_is_told_what_it_belongs_to()
{
    let text = "
        struct Part { u8 kind; padding[1]; u16 size; };
        union Any { u32 whole; u16 half; };
        struct All { u8 *far : u8; Part parts[2]; Any any; };
        All all @ 0; u8 single @ 20; Part inside @ 20;";
    let outcome = found_pattern(text, &BYTES);
    assert_eq!(names_at(&outcome, 0), "all/far");
    // What a pointer points at is in the pointer, also where it is inside of something else.
    assert_eq!(names_at(&outcome, 8), "all/far/*far");
    assert_eq!(names_at(&outcome, 1), "all/parts/[0]/kind");
    assert_eq!(names_at(&outcome, 2), "all/parts/[0]");
    assert_eq!(names_at(&outcome, 7), "all/parts/[1]/size");
    // Of what lies over one another the shortest is meant.
    assert_eq!(names_at(&outcome, 10).rsplit('/').next(), Some("half"));
    assert_eq!(names_at(&outcome, 12).rsplit('/').next(), Some("whole"));
    assert_eq!(names_at(&outcome, 20), "inside/kind");
    assert_eq!(names_at(&outcome, 23), "inside/size");
    assert_eq!(names_at(&outcome, 25), "");
    assert_eq!(names_at(&outcome, u64::MAX), "");
}

#[test]
fn many_bytes_are_asked_about_quickly()
{
    let bytes = vec![0_u8; 100_000];
    let outcome = found_template("while (!FEof()) { struct { uchar a; uchar b; } part; }", &bytes);
    assert_eq!(names_at(&outcome, 99_999), "part[49999]/b");
    let begun = Instant::now();
    for at in 0..100_000
    {
        assert_eq!(outcome.field_at(at).len(), 2);
    }
    // Going through all the fields for each byte would take minutes.
    assert!(begun.elapsed() < Duration::from_secs(20), "{:?}", begun.elapsed());
}

#[test]
fn nothing_found_is_no_reason_to_fail()
{
    let outcome = Outcome::default();
    assert_eq!((outcome.walk().count(), outcome.field_at(0).len()), (0, 0));
}
