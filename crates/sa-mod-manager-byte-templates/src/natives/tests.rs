//! What the built-in functions and types come to.

mod editor;

use crate::trials::{at, each, each_printed, found_pattern, found_template, notes, shown, stopped, warnings};
use crate::{Dialect, FieldValue};

#[test]
fn a_text_is_laid_out_as_its_brackets_say()
{
    let text = |layout: &str, values: &str| return format!("std::format(\"{layout}\", {values})");
    for (layout, values, wanted) in [
        ("{}-{}", "1, \"b\"", "1-b"),
        ("{1} {0} {1}", "1, 2", "2 1 2"),
        ("{:#X} {:#010x} {:04}", "255, 255, 7", "0XFF 0x000000ff 0007"),
        ("{:b} {:#b} {:o}", "5, 5, 8", "101 0b101 10"),
        ("[{:>5}] [{:<5}] [{:^5}] [{:*^5}]", "1, 2, 3, 4", "[    1] [2    ] [  3  ] [**4**]"),
        ("{:.2f} {:.0f} {:8.3f}", "3.14159, 2.5, 1.5", "3.14 2    1.500"),
        ("{:+} {:+}", "5, -5", "+5 -5"),
        ("{:>6} {:.2}", "\"abc\", \"abc\"", "   abc ab"),
        ("{{}} {}", "true", "{} true"),
        ("{} {:c} {:d}", "'x', 65, 'x'", "x A 120"),
        ("{:x}", "-255", "-ff"),
    ]
    {
        each(&[(&text(layout, values), wanted)], &[]);
    }
    assert!(stopped("std::print(\"{} {}\", 1);", Dialect::Pattern, &[]).message.contains("{}"));
    assert!(stopped("std::print(\"{\", 1);", Dialect::Pattern, &[]).message.contains('{'));
}

#[test]
fn a_text_is_laid_out_as_its_percents_say()
{
    each_printed(
        &[
            ("5d", "42", "   42"),
            ("-5d|", "42", "42   |"),
            ("05d", "-42", "-0042"),
            ("+d", "42", "+42"),
            ("x", "255", "ff"),
            ("#X", "255", "0XFF"),
            ("08X", "-1", "FFFFFFFF"),
            ("u", "-1", "4294967295"),
            ("Lu", "-1", "18446744073709551615"),
            ("lld", "5", "5"),
            ("o", "8", "10"),
            ("c", "65", "A"),
            (".2f", "3.14159", "3.14"),
            ("8.3f", "3.14159", "   3.142"),
            ("e", "12345.678", "1.234568e+04"),
            ("g", "0.5", "0.5"),
            ("s", "\"text\"", "text"),
            (".2s", "\"text\"", "te"),
            ("6s", "\"text\"", "  text"),
            ("d%%", "7", "7%"),
        ],
        &[],
    );
    let outcome = found_template("Printf(\"a\"); Printf(\"b\\nc\"); Printf(\"\\n\"); Warning(\"%s!\", \"careful\");", &[]);
    assert_eq!(notes(&outcome), ["ab", "c"]);
    assert_eq!(warnings(&outcome), ["careful!"]);
}

#[test]
fn texts_are_looked_into_and_changed()
{
    each(
        &[
            ("std::string::length(\"abc\")", "3"),
            ("std::string::at(\"abc\", 1)", "b"),
            ("std::string::substr(\"abcdef\", 2, 3)", "cde"),
            ("std::string::contains(\"abc\", \"bc\")", "true"),
            ("std::string::starts_with(\"abc\", \"bc\")", "false"),
            ("std::string::ends_with(\"abc\", \"bc\")", "true"),
            ("std::string::to_upper(\"aBc\") + std::string::to_lower(\"XyZ\")", "ABCxyz"),
            ("std::string::parse_int(\"ff\", 16)", "255"),
            ("std::string::parse_int(\"-12\", 10)", "-12"),
            ("std::string::parse_float(\"1.5\")", "1.5"),
            ("std::string::to_string(12)", "12"),
            ("std::string::replace(\"a-b-c\", \"-\", \"+\")", "a+b+c"),
            ("std::string::reverse(\"abc\")", "cba"),
            ("std::ctype::isdigit('5')", "true"),
            ("std::ctype::isalpha('5')", "false"),
            ("builtin::std::string::length(\"four\")", "4"),
        ],
        &[],
    );
    each_printed(
        &[
            ("d", "Strlen(\"abc\")", "3"),
            ("d", "Strcmp(\"abc\", \"abd\")", "-1"),
            ("d", "Stricmp(\"ABC\", \"abc\")", "0"),
            ("d", "Strncmp(\"abc\", \"abd\", 2)", "0"),
            ("d", "Strstr(\"abcabc\", \"ca\")", "2"),
            ("d", "Strchr(\"abc\", 'z')", "-1"),
            ("s", "SubStr(\"abcdef\", 2, 3)", "cde"),
            ("s", "SubStr(\"abcdef\", 4)", "ef"),
            ("s", "StrDel(\"abcdef\", 1, 3)", "aef"),
            ("s", "Str(\"%d-%d\", 1, 2)", "1-2"),
            ("d", "Atoi(\"42abc\")", "42"),
            ("d", "BinaryStrToInt(\"1010\")", "10"),
        ],
        &[],
    );
    let text = "local string s = \"abc\"; Strcat(s, \"def\"); local char c[8]; Strcpy(c, s); local uchar m[4]; Memset(m, 7, 4); Memcpy(m, c, 2); Printf(\"%s %s %d %d\", s, c, m[1], m[3]);";
    assert_eq!(notes(&found_template(text, &[])).concat(), "abcdef abcdef 98 7");
}

#[test]
fn numbers_are_worked_on()
{
    each(
        &[
            ("std::math::min(3, 5) + std::math::max(3, 5)", "8"),
            ("std::math::abs(-5)", "5"),
            ("std::math::floor(2.7)", "2"),
            ("std::math::ceil(2.1)", "3"),
            ("std::math::round(2.5)", "3"),
            ("std::math::pow(2, 10)", "1024"),
            ("std::math::sqrt(16)", "4"),
            ("std::math::log10(1000)", "3"),
            ("std::math::clamp(12, 0, 10)", "10"),
            ("std::math::sign(-3)", "-1"),
            ("std::bit::popcount(255)", "8"),
            ("std::mem::align_to(16, 17)", "32"),
        ],
        &[],
    );
    each_printed(&[("d", "Max(3, 5) - Min(3, 5)", "2"), ("d", "Abs(-5)", "5"), ("d", "(int)Ceil(7.0 / 4)", "2"), ("g", "Pow(2, 0.5) * Pow(2, 0.5)", "2")], &[]);
}

#[test]
fn the_file_is_asked_and_searched()
{
    let bytes = b"\x01\x02\x03\x84needle and needle\0rest\n".as_slice();
    each(
        &[
            ("std::mem::size()", "27"),
            ("std::mem::base_address()", "0"),
            ("std::mem::read_unsigned(1, 2)", "770"),
            ("std::mem::read_unsigned(0, 4, std::mem::Endian::Big)", "16909188"),
            ("std::mem::read_signed(3, 1)", "-124"),
            ("std::mem::read_string(4, 6)", "needle"),
            ("std::mem::find_string(0, \"needle\")", "4"),
            ("std::mem::find_string(1, \"needle\")", "15"),
            ("std::mem::find_sequence(0, 0x6E, 0x65)", "4"),
            ("std::mem::find_sequence_in_range(0, 5, 27, 0x6E, 0x65)", "15"),
            ("std::mem::find_string(0, \"none\")", "-1"),
            ("std::mem::eof()", "false"),
        ],
        bytes,
    );
    each_printed(
        &[
            ("d", "FileSize()", "27"),
            ("d", "ReadUShort(1)", "770"),
            ("d", "ReadByte(3)", "-124"),
            ("u", "ReadUInt(0)", "2214789633"),
            ("s", "ReadString(4)", "needle and needle"),
            ("d", "ReadStringLength(4)", "18"),
            ("d", "FindFirst(\"needle\")", "4"),
            ("d", "FindFirst(\"NEEDLE\", 1, 0, 0, 0.0, 1, 5, 22)", "-1"),
            ("d", "FindFirst(\"NEEDLE\", 0, 0, 0, 0.0, 1, 5, 22)", "15"),
            ("d", "FEof()", "0"),
            ("d", "IsLittleEndian()", "1"),
        ],
        bytes,
    );
    let outcome = found_template("uint a; BigEndian(); FSeek(0); uint b; Printf(\"%d %d %d\", FTell(), IsBigEndian(), ReadUShort(0));", bytes);
    assert_eq!(notes(&outcome).concat(), "4 1 258");
    each_printed(&[("X", "Checksum(CHECKSUM_CRC32, 0, 9)", "CBF43926"), ("d", "Checksum(CHECKSUM_BYTE, 0, 9)", "477")], b"123456789");
}

#[test]
fn a_moment_is_shown_as_a_date()
{
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&1_234_567_890_u32.to_le_bytes());
    bytes.extend_from_slice(&1_234_567_890_u64.to_le_bytes());
    bytes.extend_from_slice(&116_444_736_000_000_000_u64.to_le_bytes());
    bytes.extend_from_slice(&0x6DAF_u16.to_le_bytes());
    bytes.extend_from_slice(&0x315A_u16.to_le_bytes());
    bytes.extend_from_slice(&2.5_f64.to_le_bytes());
    let outcome = found_pattern("import type.time; type::time32_t a @ 0; type::time64_t b @ 4; type::FILETIME c @ 12; type::DOSTime d @ 20; type::DOSDate e @ 22;", &bytes);
    assert_eq!(shown(&outcome, "a", &bytes), "2009-02-13 23:31:30");
    assert_eq!(shown(&outcome, "b", &bytes), "2009-02-13 23:31:30");
    assert_eq!(shown(&outcome, "c", &bytes), "1970-01-01 00:00:00");
    assert_eq!(shown(&outcome, "d", &bytes), "13:45:30");
    assert_eq!(shown(&outcome, "e", &bytes), "2004-10-26");
    let outcome = found_template("time_t a; time64_t b; FILETIME c; DOSTIME d; DOSDATE e; OLETIME f; Printf(\"%s|%s\", DosDateToString(e), TimeTToString(a, \"yyyy\"));", &bytes);
    assert_eq!(shown(&outcome, "a", &bytes), "2009-02-13 23:31:30");
    assert_eq!(shown(&outcome, "f", &bytes), "1900-01-01 12:00:00");
    assert_eq!(notes(&outcome).concat(), "2004-10-26|2009");
    // No number is a date that cannot be shown.
    let odd = [0xFF_u8; 40];
    found_template("time_t a; time64_t b; FILETIME c; DOSTIME d; DOSDATE e; OLETIME f;", &odd);
    each(&[("std::time::format(std::time::to_utc(0), \"%Y/%m/%d %H:%M\")", "1970/01/01 00:00")], &[]);
}

#[test]
fn the_usual_library_has_types_of_its_own()
{
    let mut bytes = vec![0x33, 0x22, 0x11, 0x00, 0x55, 0x44, 0x77, 0x66, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
    bytes.extend_from_slice(&[0xE5, 0x8E, 0x26, 0xC0, 0xBB, 0x78, 0xFF, 0x80, 0x00, 0x40]);
    bytes.extend_from_slice(b"\x04textname\0tail");
    let text = "
        #include <std/mem.pat>
        import type.guid; import type.leb128; import type.color; import std.string;
        type::GUID guid @ 0; type::uLEB128 unsigned_one @ 16; type::sLEB128 signed_one @ 19;
        type::RGB8 color @ 22; type::Hex<u16> hexed @ 0; type::Size<u16> size @ 0; type::Magic<\"\\x33\\x22\"> magic @ 0;
        std::string::SizedString<u8> sized @ 26; std::string::NullString ended @ 31; type::Path path @ 31;
        std::mem::Bytes<3> some @ 0; type::float16 half @ 24;";
    let outcome = found_pattern(text, &bytes);
    assert_eq!(shown(&outcome, "guid", &bytes), "{00112233-4455-6677-8899-AABBCCDDEEFF}");
    assert_eq!((shown(&outcome, "unsigned_one", &bytes).as_str(), at(&outcome, "unsigned_one").length), ("624485", 3));
    assert_eq!(shown(&outcome, "signed_one", &bytes), "-123456");
    assert_eq!(at(&outcome, "color").color, Some([0xFF, 0x80, 0]));
    assert_eq!(shown(&outcome, "hexed", &bytes), "0x2233");
    assert_eq!(shown(&outcome, "size", &bytes), "8.55 KiB");
    assert_eq!(shown(&outcome, "ended", &bytes), "name");
    assert_eq!(at(&outcome, "ended").length, 5);
    assert_eq!(shown(&outcome, "sized", &bytes), "text");
    assert_eq!(shown(&outcome, "half", &bytes), "2");
    let fault = stopped("type::Magic<\"PK\"> magic @ 0;", Dialect::Pattern, &bytes);
    assert!(fault.message.contains("PK"), "{fault}");
}

#[test]
fn the_window_functions_do_no_harm()
{
    let text = "
        RequiresVersion(12); DisplayFormatHex(); ExpandAll(); OutputPaneClear();
        AddBookmark(0, \"here\", \"int\", 1); local string name = GetFileName();
        uchar x; if (function_exists(ReadUInt) && !function_exists(ReadNothing)) Printf(\"%d\", Strlen(name));";
    let outcome = found_template(text, &[1]);
    assert_eq!(notes(&outcome).concat(), "0");
    let outcome = found_template("WriteUInt(0, 5); uint x; Printf(\"%d\", x);", &[1, 0, 0, 0]);
    assert_eq!(notes(&outcome).concat(), "1");
    assert_eq!(warnings(&outcome).len(), 1);
}

#[test]
fn a_field_can_be_asked_about_and_dressed_by_a_function()
{
    let text = "
        import std.core;
        enum Kind : u8 { One = 1 };
        struct Part { u8 kind; std::core::set_display_name(kind, \"Kind\"); std::core::set_pattern_color(kind, 0xFF0000FF); std::core::set_pattern_comment(kind, \"said\"); std::print(\"{}\", std::core::array_index()); } [[name(\"part\")]];
        Part parts[2] @ 0; Kind good @ 0; Kind bad @ 1;
        std::print(\"{} {} {} {}\", std::core::is_valid_enum(good), std::core::is_valid_enum(bad), std::core::has_member(parts[0], \"kind\"), std::core::has_member(parts[0], \"none\"));
        std::core::set_endian(std::mem::Endian::Big); u16 turned @ 0; std::print(\"{}\", turned);";
    let outcome = found_pattern(text, &[1, 2]);
    assert_eq!(notes(&outcome), ["0", "1", "true false true false", "258"]);
    let kind = &at(&outcome, "parts").children[0].children[0];
    assert_eq!((kind.name.as_str(), kind.color, kind.comment.as_deref()), ("Kind", Some([0xFF, 0, 0]), Some("said")));
    assert!(matches!(at(&outcome, "good").value, FieldValue::Enumerated { .. }));
}

#[test]
fn sums_and_bits_are_worked_out_over_the_file()
{
    each(
        &[
            ("std::math::accumulate(0, 9)", "477"),
            ("std::mem::read_bits(0, 4, 8)", "35"),
            ("std::mem::reached(0)", "true"),
            ("type::escape_bytes(\"a\\x01\")", "a\\x01"),
            ("std::ctype::isgraph(' ')", "false"),
        ],
        b"123456789",
    );
    let text = "u8 all[9] @ 0; std::print(\"{:X}\", std::hash::crc32(all, 0xFFFFFFFF, 0x04C11DB7, 0xFFFFFFFF, true, true));";
    assert_eq!(notes(&found_pattern(text, b"123456789")), ["CBF43926"]);
    let text = "struct S { u8 a; std::mem::AlignTo<4>; u8 b; }; S s @ 0; std::time::DOSDate date @ 0; std::print(std::time::format_dos_date(date));";
    let outcome = found_pattern(text, &[0x5A, 0x31, 0, 0, 9, 0, 0, 0]);
    assert_eq!(at(&outcome, "s/b").at, 4);
    assert_eq!(notes(&outcome), ["26/10/2004"]);
}
