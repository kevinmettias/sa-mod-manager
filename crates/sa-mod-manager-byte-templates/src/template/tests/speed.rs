//! How long much of everything takes. Only a release build says anything about it:
//! `cargo test --release -p sa-mod-manager-byte-templates -- --ignored --nocapture speed`

use super::*;
use std::time::Instant;

fn timed(name: &str, text: &str, dialect: Dialect, bytes: &[u8]) -> Outcome
{
    let begun = Instant::now();
    let outcome = found(text, dialect, bytes);
    let run = begun.elapsed();
    let count = outcome.walk().count();
    let begun = Instant::now();
    for at in 0..100_000
    {
        std::hint::black_box(outcome.field_at(at));
    }
    println!("{name}: {count} fields in {run:?}, 100000 bytes looked up in {:?}", begun.elapsed());
    return outcome;
}

#[test]
#[ignore = "it measures, which takes a quiet machine and a release build"]
fn two_hundred_thousand_fields()
{
    let bytes: Vec<u8> = (0..2_000_000_u32).map(|number| return u8::try_from(number % 251).expect("a byte")).collect();
    let plain = "struct Entry { u32 id; float x; float y; u8 kind; }; Entry entries[40000] @ 0;";
    assert_eq!(timed("structures of a pattern", plain, Dialect::Pattern, &bytes).walk().count(), 200_001);
    let dressed = "
        enum Kind : u8 { None, Some, Many = 5 ... 200 };
        bitfield Flags { a : 3; b : 5; };
        fn shown(ref auto entry) { return std::format(\"{} at {}\", entry.id, entry.x); };
        struct Entry { u32 id; float x; if (id % 2 == 0) { Kind kind; } else { Flags flags; } u16 many[id % 3]; } [[format(\"shown\")]];
        Entry entries[while($ < 700000)] @ 0;";
    timed("conditions, bits and functions of a pattern", dressed, Dialect::Pattern, &bytes);
    let plain = "typedef struct { uint id; float x; float y; uchar kind; } ENTRY; ENTRY entries[40000];";
    assert_eq!(timed("structures of a template", plain, Dialect::Template, &bytes).walk().count(), 200_001);
    let loose = "local int i; for (i = 0; i < 50000; i++) { struct { uint id; ushort x; if (id & 1) uchar more; else ushort less; } entry <comment=Said>; } string Said(uint &e) { return \"\"; }";
    timed("a loop of a template", loose, Dialect::Template, &bytes);
    let nested = "struct Far { u16 a; u8 *next : u8; }; struct Row { Far far[10]; }; Row rows[4000] @ 0;";
    timed("pointers in lists of a pattern", nested, Dialect::Pattern, &bytes);
}

#[test]
#[ignore = "it takes long: many more damaged templates than each test run can wait for"]
fn a_long_run_of_damaged_templates()
{
    let begun = Instant::now();
    for seed in 1..=60_u64
    {
        damaged::mix_up(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15), 250);
    }
    println!("damaged templates ran for {:?}", begun.elapsed());
}
