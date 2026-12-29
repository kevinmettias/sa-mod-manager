//! Structures, unions, arrays, pointers, and where they are put.

use crate::trials::{at, found_pattern, found_template, notes, shown, stopped};
use crate::{Dialect, FieldValue, Outcome};
use sa_mod_manager_byte_editing::values::ValueKind;

/// The names, places and lengths of what is in a field.
fn parts<'o>(outcome: &'o Outcome, path: &str) -> Vec<(&'o str, u64, u64)>
{
    return at(outcome, path).children.iter().map(|field| return (field.name.as_str(), field.at, field.length)).collect();
}

const COUNTING: [u8; 32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31];

#[test]
fn every_plain_type_has_its_length_and_order()
{
    let text = "
        struct All { u8 a; be u16 b; u24 c; s32 d; padding[2]; u64 e; bool f; char g; float h; char i[3]; };
        All all @ 0; be u48 wide @ 0; le u128 widest @ 0; double real @ 8;";
    let outcome = found_pattern(text, &COUNTING);
    assert_eq!(
        parts(&outcome, "all"),
        [("a", 0, 1), ("b", 1, 2), ("c", 3, 3), ("d", 6, 4), ("e", 12, 8), ("f", 20, 1), ("g", 21, 1), ("h", 22, 4), ("i", 26, 3)]
    );
    assert_eq!(shown(&outcome, "all/b", &COUNTING), "258");
    assert_eq!(shown(&outcome, "all/c", &COUNTING), (0x05_04_03).to_string());
    assert_eq!(shown(&outcome, "wide", &COUNTING), 0x0001_0203_0405_u64.to_string());
    assert_eq!(at(&outcome, "widest").length, 16);
    assert_eq!(at(&outcome, "all/b").type_name, "u16");
}

#[test]
fn a_structure_takes_what_it_is_made_of()
{
    let text = "
        struct Base { u8 a; u8 b; };
        struct Second { u8 c; };
        struct Whole : Base, Second { u8 d; u8 sum = a + c; std::print(\"{} {}\", sum, addressof(this)); };
        Whole whole @ 4;";
    let outcome = found_pattern(text, &COUNTING);
    assert_eq!(parts(&outcome, "whole"), [("a", 4, 1), ("b", 5, 1), ("c", 6, 1), ("d", 7, 1)]);
    assert_eq!(notes(&outcome), ["10 4"]);
}

#[test]
fn the_members_of_a_union_begin_together()
{
    let outcome = found_pattern("union Any { u8 small; u32 large; u16 half; }; struct S { u8 a; Any any; u8 b; }; S s @ 0;", &COUNTING);
    assert_eq!(parts(&outcome, "s/any"), [("small", 1, 1), ("large", 1, 4), ("half", 1, 2)]);
    assert_eq!(at(&outcome, "s/b").at, 5);
    let outcome = found_template("byte a; union { uchar small; uint large; struct { short x; short y; int z; } parts; } any; byte b;", &COUNTING);
    assert_eq!(parts(&outcome, "any"), [("small", 1, 1), ("large", 1, 4), ("parts", 1, 8)]);
    assert_eq!(at(&outcome, "b").at, 9);
}

#[test]
fn a_type_is_made_from_types_and_numbers()
{
    let text = "
        struct Pair<A, B> { A first; B second; };
        struct Many<T, auto N> { T entries[N]; std::print(\"{} {}\", N, sizeof(T)); };
        using Twice<T> = Pair<T, T>;
        using Word = be u16;
        Many<Twice<Word>, 3> many @ 0;";
    let outcome = found_pattern(text, &COUNTING);
    assert_eq!(notes(&outcome), ["3 4"]);
    assert_eq!(shown(&outcome, "many/entries/[2]/second", &COUNTING), "2571");
}

#[test]
fn arrays_end_where_they_are_told_to()
{
    let text = "
        u8 fixed[3] @ 1;
        u16 until[while($ < 8)] @ 0;
        char name[] @ 0x14;
        struct Entry { u8 x; u8 y; }; Entry entries[4] @ 8;
        u8 to_the_end[while(!std::mem::eof())] @ 16;
        u8 none[0] @ 0;";
    let mut bytes = COUNTING;
    bytes[20..24].copy_from_slice(b"abc\0");
    let outcome = found_pattern(text, &bytes);
    assert_eq!((at(&outcome, "fixed").length, at(&outcome, "until").length, at(&outcome, "to_the_end").length), (3, 8, 16));
    assert_eq!(shown(&outcome, "name", &bytes), "abc");
    assert_eq!(at(&outcome, "entries/[3]/y").at, 15);
    assert!(matches!(at(&outcome, "fixed").value, FieldValue::Row { count: 3, .. }));
}

#[test]
fn a_pointer_has_what_it_points_at_in_it()
{
    let mut bytes = [0_u8; 32];
    bytes[0] = 8;
    bytes[1] = 4;
    bytes[2] = 200;
    bytes[8..12].copy_from_slice(&[1, 2, 3, 4]);
    let text = "
        fn from_ten(u128 offset) { return 10; };
        struct S { u8 *near : u8; u16 *far : u8 [[pointer_base(\"from_ten\")]]; u8 *lost : u8; u8 *list[2] : u8; u8 after; };
        S s @ 0;";
    let outcome = found_pattern(text, &bytes);
    let near = at(&outcome, "s/near");
    assert_eq!((near.at, near.length, near.children[0].at), (0, 1, 8));
    assert_eq!(near.value, FieldValue::Pointer { kind: ValueKind::parse("u8").expect("known"), to: 8 });
    assert_eq!(at(&outcome, "s/far").children[0].at, 14);
    assert_eq!(at(&outcome, "s/lost").children, []);
    assert_eq!(at(&outcome, "s/after").at, 4);
}

#[test]
fn an_enumeration_names_its_numbers()
{
    let bytes = [1, 0x25, 9, 0x10];
    let text = "
        enum Kind : u8 { Zero, One, Sixteen = 0x10, Many = 0x20 ... 0x2F };
        Kind kinds[4] @ 0; Kind one @ 0; Kind many @ 1; Kind none @ 2;
        std::print(\"{} {} {}\", one, u8(Kind::Sixteen), one == Kind::One);";
    let outcome = found_pattern(text, &bytes);
    assert_eq!(notes(&outcome), ["Kind::One 16 true"]);
    assert_eq!(shown(&outcome, "one", &bytes), "One (1)");
    assert_eq!(shown(&outcome, "many", &bytes), "Many (37)");
    assert_eq!(shown(&outcome, "none", &bytes), "9");
    let FieldValue::Enumerated { choices, .. } = &at(&outcome, "one").value else { panic!("no enumeration") };
    assert_eq!(choices[2], ("Sixteen".to_string(), 16));
    let outcome = found_template("typedef enum <uchar> Kind { A = 1, B, C = 9 } KIND; KIND a; KIND b; local KIND c = B; Printf(\"%d %s %s\", c, EnumToString(a), EnumToString(c));", &[9, 2]);
    assert_eq!(notes(&outcome).concat(), "2 C B");
}

#[test]
fn what_is_around_a_field_can_be_asked_for()
{
    let text = "
        struct Inner { u8 x[parent.count]; u8 last = parent.parent.top; };
        struct Outer { u8 count; Inner inner; };
        struct Top { u8 top; padding[1]; Outer outer; };
        Top t @ 0;
        std::print(\"{} {} {} {}\", addressof(t.outer.inner), sizeof(t), t.outer.inner.last, std::core::member_count(t));";
    assert_eq!(notes(&found_pattern(text, &COUNTING)), ["3 5 0 2"]);
    let text = "
        typedef struct { uchar n; struct { uchar y; Printf(\"%d %d \", parentof(this).n, startof(this)); } inner; } Outer <read=Str(\"%d\", this.n)>;
        Outer a; Outer b;
        Printf(\"%d %d %d %d\", exists(b.inner.y), exists(b.outer.y), sizeof(a), startof(b));";
    let outcome = found_template(text, &COUNTING);
    assert_eq!(notes(&outcome).concat(), "0 1 2 3 1 0 2 2");
    assert_eq!(shown(&outcome, "b", &COUNTING), "2");
}

#[test]
fn a_name_that_is_used_again_becomes_a_list()
{
    let text = "
        while (FTell() < 6) { struct { uchar kind; uchar size; } part; }
        Printf(\"%d %d %d\", part.kind, part[0].kind, part[2].size);
        struct Later; struct Row (int width) { uchar cells[width]; }; Row row(3); Row rows[2](2);
        struct Later { uchar z; } later;";
    let outcome = found_template(text, &COUNTING);
    assert_eq!(notes(&outcome).concat(), "4 0 5");
    assert_eq!(at(&outcome, "row").length, 3);
    assert_eq!(at(&outcome, "rows/[1]").at, 11);
    assert_eq!(at(&outcome, "later").at, 13);
}

#[test]
fn a_place_can_be_gone_to_and_left_again()
{
    let text = "
        #pragma base_address 0x100
        u8 first @ 0x100; u8 second @ 0x104; u32 here = $; $ = 0x108; u8 third @ $; $ += 2;
        struct S { u8 a; u8 b @ 0x110; u8 c; $ = 0x11A; u8 d; }; S s @ 0x102;
        std::print(\"{} {} {}\", here, $, $[0x105]);";
    let outcome = found_pattern(text, &COUNTING);
    assert_eq!((at(&outcome, "first").at, at(&outcome, "second").at, at(&outcome, "third").at), (0, 4, 8));
    assert_eq!(parts(&outcome, "s"), [("a", 2, 1), ("b", 16, 1), ("c", 3, 1), ("d", 26, 1)]);
    // Behind what the pattern itself puts somewhere it goes on, and in a structure it does not.
    assert_eq!(notes(&outcome), ["261 283 5"]);
    let outcome = found_template("FSeek(4); uchar a; FSkip(-2); uchar b; local int64 at = FTell(); FSeek(at + 10); uchar c;", &COUNTING);
    assert_eq!((at(&outcome, "a").at, at(&outcome, "b").at, at(&outcome, "c").at), (4, 3, 14));
}

#[test]
fn a_variable_may_be_a_whole_structure()
{
    let text = "
        struct Pair { u8 a; u16 b; };
        fn made(u8 x) { Pair pair; pair.a = x; pair.b = x * 2; return pair; };
        Pair mine = made(21);
        Pair there @ 4; Pair copied = there;
        std::print(\"{} {} {} {}\", mine.a, mine.b, copied.a, sizeof(Pair));";
    assert_eq!(notes(&found_pattern(text, &COUNTING)), ["21 42 4 3"]);
    let text = "typedef struct { int x; char name[4]; } Pair; local Pair pair; pair.x = 5; pair.name = \"abc\"; Printf(\"%d %s %d\", pair.x, pair.name, sizeof(Pair));";
    let outcome = found_template(text, &[]);
    assert_eq!(notes(&outcome).concat(), "5 abc 8");
    assert_eq!(outcome.fields, []);
}

#[test]
fn another_section_is_refused_by_name()
{
    let fault = stopped("u32 made @ 0 in 1;", Dialect::Pattern, &COUNTING);
    assert!(fault.message.contains("section"), "{fault}");
}
