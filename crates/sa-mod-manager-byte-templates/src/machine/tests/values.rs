//! Expressions, and what texts and numbers are taken for.

use crate::trials::{each, each_printed, found_pattern, found_template, notes, stopped};
use crate::{Dialect, NoIncludes, RunOptions, Template};

#[test]
fn numbers_are_worked_out_the_way_they_are_written()
{
    each(
        &[
            ("1 + 2 * 3", "7"),
            ("(1 + 2) * 3", "9"),
            ("7 / 2", "3"),
            ("-7 / 2", "-3"),
            ("-7 % 3", "-1"),
            ("7.0 / 2", "3.5"),
            ("1 << 40", "1099511627776"),
            ("0xFF & ~0x0F", "240"),
            ("0b1010 ^ 0o17", "5"),
            ("1'000'000U", "1000000"),
            ("5 > 3 && 2 >= 2", "true"),
            ("true ^^ true", "false"),
            ("!0 || false", "true"),
            ("3 == 3.0", "true"),
            ("1 ? 10 : 20", "10"),
            ("0 ? 10 : 0 ? 20 : 30", "30"),
            ("'A' + 1", "66"),
            ("'A'", "A"),
            ("\"a\" + \"bc\"", "abc"),
            ("\"ab\" * 3", "ababab"),
            ("\"abc\" < \"abd\"", "true"),
            ("\"a\\x41\\n\"", "aA\n"),
            ("u8(0x1FF)", "255"),
            ("s8(0xFF)", "-1"),
            ("u32(-1)", "4294967295"),
            ("u32(3.9)", "3"),
            ("float(1) / 4", "0.25"),
            ("sizeof(u24) + sizeof(double)", "11"),
            ("$ + 1", "1"),
            ("$[2]", "52"),
        ],
        &[0x12, 0x34, 0x34],
    );
}

#[test]
fn the_other_language_has_its_own_ways_with_numbers()
{
    each_printed(
        &[
            ("d", "7 / 2", "3"),
            ("g", "7 / 2.0", "3.5"),
            ("d", "0FFh + 1", "256"),
            ("d", "'a'", "97"),
            ("d", "(int)3.9", "3"),
            ("d", "(byte)200", "-56"),
            ("u", "(uint)-1", "4294967295"),
                ("d", "sizeof(int64)", "8"),
            ("s", "\"ab\" + \"cd\"", "abcd"),
            ("d", "\"ab\" == \"ab\"", "1"),
            ("d", "true + TRUE", "2"),
            ("d", "5 >> 1 << 2", "8"),
        ],
        &[],
    );
}

#[test]
fn variables_wrap_as_their_type_does()
{
    let outcome = found_pattern("u8 x = 250; x += 10; s8 y = 127; y = y + 1; bool z = 5; std::print(\"{} {} {}\", x, y, z);", &[]);
    assert_eq!(notes(&outcome), ["4 -128 true"]);
    let outcome = found_template("local uchar x = 250; x += 10; local int i = 2147483647; i++; local float f = 0.1; Printf(\"%d %d %d\\n\", x, i, x++ + ++x);", &[]);
    assert_eq!(notes(&outcome).concat(), "4 -2147483648 10");
}

#[test]
fn what_cannot_be_worked_out_is_a_fault_and_no_panic()
{
    for (text, wanted) in [
        ("u32 x = 1 / 0;", "divided by zero"),
        ("u32 x = 1 % 0;", "divided by zero"),
        ("u32 x = \"a\" - 1;", "text"),
        ("u32 x = nowhere;", "`nowhere`"),
        ("nowhere();", "`nowhere`"),
        ("Nowhere x;", "`Nowhere`"),
        ("str s = \"abc\"; std::print(\"{}\", s[7]);", "7"),
        ("u32 x[4]; std::print(\"{}\", x[4]);", "4"),
        ("struct A { u8 a; }; A a @ 0; std::print(\"{}\", a.b);", "`b`"),
        ("fn f(u8 a) { return a; }; f();", "`a`"),
    ]
    {
        let fault = stopped(text, Dialect::Pattern, &[0; 16]);
        assert!(fault.message.contains(wanted), "{text}\n{fault}");
        assert_eq!(fault.line, 1);
    }
    for expression in ["-170141183460469231731687303715884105727 - 5", "170141183460469231731687303715884105727 * 9", "1 << 500", "1 >> -3", "u128(-1) + 1", "s128(-1) * s128(-1)"]
    {
        // Whatever it comes to, it comes to something.
        let template = Template::parse(&format!("auto x = {expression}; std::print(\"{{}}\", x);"), Dialect::Pattern, &NoIncludes).expect("known");
        std::hint::black_box(template.run(&[0_u8; 4].as_slice(), &RunOptions::default()));
    }
    assert!(stopped("local int x = 1 / 0;", Dialect::Template, &[]).message.contains("divided by zero"));
}

#[test]
fn a_pattern_looks_at_bits_before_it_compares()
{
    each(
        &[
            ("0x85 & 0x80 == 0x80", "true"),
            ("4 | 1 != 5", "false"),
            ("6 ^ 2 < 5 && 1 << 1 == 2", "true"),
            ("'''", "'"),
            ("\"ab\" == \"ab\\0\"", "true"),
            ("std::string::length(\"ab\\0\")", "3"),
        ],
        &[],
    );
    // C compares first, and so does the 010 Editor.
    each_printed(&[("d", "0x85 & 0x80 == 0x80", "1"), ("d", "4 | 1 != 5", "5"), ("s", "\"\\101\\x42\\0C\"", "AB"), ("d", "(1, 2, 3)", "3")], &[]);
}

#[test]
fn a_cast_with_an_order_turns_the_bytes()
{
    let bytes = [0x12, 0x34, 0x56, 0x78];
    let text = "u16 x @ 0; std::print(\"{:X} {:X} {:X} {:X}\", be u16(x), le u16(x), u16(x), be u32(0x11223344));";
    assert_eq!(notes(&found_pattern(text, &bytes)), ["1234 3412 3412 44332211"]);
    // It goes by what the file is said to have, and not by what the structure around it has.
    let text = "struct S { u16 x; u16 same = le u16(x); }; be S s @ 0; std::print(\"{:X} {:X}\", s.x, s.same);";
    assert_eq!(notes(&found_pattern(text, &bytes)), ["1234 1234"]);
    let text = "#pragma endian big\nu16 x @ 0; std::print(\"{:X} {:X} {:X}\", x, le u16(x), std::mem::read_unsigned(0, 2));";
    assert_eq!(notes(&found_pattern(text, &bytes)), ["1234 3412 3412"]);
}

#[test]
fn an_order_goes_to_everything_in_a_structure()
{
    let text = "
        enum Kind : u16 { One = 1 }; struct Inner { u16 a; le u16 b; }; struct Outer { Kind kind; Inner inner[1]; u16 after; };
        be Outer outer @ 0; u16 plain @ 0;
        std::print(\"{} {} {} {} {}\", outer.kind, outer.inner[0].a, outer.inner[0].b, outer.after, plain);";
    assert_eq!(notes(&found_pattern(text, &[0, 1, 0, 2, 3, 0, 0, 4])), ["Kind::One 2 3 4 256"]);
}

#[test]
fn an_enumeration_is_known_by_its_other_names()
{
    let text = "
        using Far; using Order = std::core::BitfieldOrder;
        enum Kind : u8 { One = 1, Two }; using Other = Kind; using Far = Other;
        std::print(\"{} {} {}\", u8(Other::Two), u8(Far::One), u8(Order::LeastToMostSignificant));
        match (2) { (1 || 2): std::print(\"either\"); (_): std::print(\"neither\"); }";
    assert_eq!(notes(&found_pattern(text, &[])), ["2 1 1", "either"]);
}

#[test]
fn lists_are_filled_and_given_to_functions()
{
    let text = "
        void Fill(uchar list[], int count) { local int i; for (i = 0; i < count; i++) list[i] = i * i; }
        int Sum(uchar &list[], int count) { local int i, sum = 0; for (i = 0; i < count; i++) sum += list[i]; return sum; }
        void Swap(int &a, int &b) { local int c = a; a = b; b = c; }
        local uchar list[5]; Fill(list, 5);
        local int first = 1, second = 2; Swap(first, second);
        local int given[3] = { 7, 8, 9 };
        local char name[8] = \"abc\"; name[1] = 'X';
        Printf(\"%d %d %d %d %s\", Sum(list, 5), first, second, given[2], name);";
    assert_eq!(notes(&found_template(text, &[])).concat(), "30 2 1 9 aXc");
    let text = "
        fn fill(ref auto list, u32 count) { for (u32 i = 0, i < count, i += 1) { list[i] = i * i; } };
        fn count(auto first, auto ... rest) { return std::sizeof_pack(rest); };
        fn sum(auto ... rest) { u32 all = 0; for (u32 i = 0, i < std::sizeof_pack(rest), i += 1) { all += rest[i]; } return all; };
        fn twice(ref u32 x) { x = x * 2; };
        u32 list[4]; fill(list, 4); u32 x = 21; twice(x);
        std::print(\"{} {} {} {}\", list[3], count(1, 2, 3), sum(1, 2, 3), x);";
    assert_eq!(notes(&found_pattern(text, &[])), ["9 2 6 42"]);
}
