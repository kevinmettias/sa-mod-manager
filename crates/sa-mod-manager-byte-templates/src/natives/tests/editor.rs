//! The functions of the 010 Editor that real templates call and that the others do not cover.

use crate::trials::{at, each_printed, found_pattern, found_template, notes, run, stopped, warnings};
use crate::{Dialect, Level};

fn printed(text: &str, bytes: &[u8]) -> String
{
    return notes(&found_template(text, bytes)).join("\n");
}

#[test]
fn a_text_is_taken_apart()
{
    let text = "
        local int n; local int64 wide; local double d; local char word[20]; local string rest; local uchar c; local uint h;
        Printf(\"%d \", SScanf(\"(12 -3.5)\", \"(%d %lf)\", n, d)); Printf(\"%d %.1f\\n\", n, d);
        Printf(\"%d \", SScanf(\"#FF10zz\", \"#%02X%2x%s\", h, n, word)); Printf(\"%d %d %s\\n\", h, n, word);
        Printf(\"%d \", SScanf(\"name=a b;12345678901\", \"name=%[^;];%Ld\", rest, wide)); Printf(\"%s %Ld\\n\", rest, wide);
        Printf(\"%d \", SScanf(\"7x\", \"%*d%c%n\", c, n)); Printf(\"%c %d\\n\", c, n);
        Printf(\"%d %d\", SScanf(\"abc\", \"%d\", n), SScanf(\"5 five\", \"%d %d\", n, h));";
    assert_eq!(printed(text, &[]), "2 12 -3.5\n3 255 16 zz\n2 a b 12345678901\n1 x 2\n0 1");
}

#[test]
fn a_date_is_read_and_written_again()
{
    let text = "
        local FILETIME f; local time_t t; local DOSDATE d; local DOSTIME m; local OLETIME o;
        Printf(\"%d %d\\n\", StringToFileTime(\"12/28/2026 13:05:09\", f), StringToTimeT(\"28.12.2026\", t, \"dd.MM.yyyy\"));
        Printf(\"%s\\n%s\\n\", FileTimeToString(f), TimeTToString(t, \"yyyy-MM-dd\"));
        StringToDosDate(\"02/29/2000\", d, \"MM/dd/yyyy\"); StringToDosTime(\"01:02:04\", m, \"hh:mm:ss\"); StringToOleTime(\"01/01/1900 12:00:00\", o);
        Printf(\"%s %s %.1f\\n\", DosDateToString(d), DosTimeToString(m), o);
        Printf(\"%d %d %d\", StringToTimeT(\"nothing\", t), StringToTimeT(\"13/45/2020 00:00:00\", t), Strlen(GetCurrentDateTime(\"hh:mm\")));";
    assert_eq!(printed(text, &[]), "0 0\n2026-12-28 13:05:09\n2026-12-28\n2000-02-29 01:02:04 2.5\n-1 -1 5");
}

#[test]
fn names_of_files_are_taken_apart()
{
    each_printed(
        &[
            ("s", "FileNameGetBase(\"C:\\\\a.b\\\\save.dat\")", "save.dat"),
            ("s", "FileNameGetBase(\"/a/save.dat\", false)", "save"),
            ("s", "FileNameGetPath(\"C:\\\\a.b\\\\save\")", "C:\\a.b\\"),
            ("s", "FileNameGetPath(\"/a/save\", false)", "/a"),
            ("s", "FileNameGetExtension(\"a.tar.gz\")", ".gz"),
            ("s", "FileNameSetExtension(\"a.b/c\", \"txt\")", "a.b/c.txt"),
            ("d", "FileExists(\"C:\\\\Windows\") + FileOpen(\"a\")", "-1"),
        ],
        &[],
    );
}

#[test]
fn values_become_bytes_and_bytes_values()
{
    let text = "
        local ushort s = 0x1234; local uchar b[4]; local uchar d[8]; local uint n = 0x40490FDB;
        ushort x; Printf(\"%X %X %X\\n\", SwapBytes(s), SwapBytes(x), SwapBytes(n));
        Printf(\"%d %02X%02X\\n\", ConvertDataToBytes(s, b), b[0], b[1]);
        ConvertDataToBytes(n, b); Printf(\"%.4f\\n\", ConvertBytesToFloat(b));
        BigEndian(); ConvertDataToBytes(1.5, d); Printf(\"%02X %.1f\\n\", d[0], ConvertBytesToDouble(d));
        Printf(\"%d%d%d%d\", IsCharAlpha('a'), IsCharNum('a'), IsCharWhitespace(' '), IsCharAlphaW('5'));";
    assert_eq!(printed(text, &[0xCD, 0xAB]), "3412 CDAB DB0F4940\n2 3412\n3.1416\n3F 1.5\n1010");
}

#[test]
fn everything_that_is_like_something_is_found()
{
    let text = "
        local TFindResults r = FindAll(\"ab\"); local int i;
        for (i = 0; i < r.count; i++) Printf(\"%d+%d \", r.start[i], r.size[i]);
        r = FindAll(\"AB\", false, false, FINDMETHOD_NORMAL, 0, 1, 4); Printf(\"%d %d\\n\", r.count, r.start[0]);
        r = FindAll(\"(?<=[x\\\\000])a\\\\w+\", true, false, FINDMETHOD_REGEX); Printf(\"%d %d %d\\n\", r.count, r.start[0], r.size[0]);
        r = FindAll(\"a?.\", true, false, FINDMETHOD_WILDCARDS); Printf(\"%d %d\\n\", r.count, r.start[0]);
        Printf(\"%d %d\", FindFirst(\"\\\\d\", true, false, FINDMETHOD_REGEX), FindFirst(\"ab\", true, false, 0, 0, false));";
    assert_eq!(printed(text, b"ab.\0abc.7"), "0+2 4+2 1 4\n1 4 3\n1 0\n8 4");
    let text = "
        local int n; Printf(\"%d %d %d \", RegExMatch(\"{0aF1}\", \"\\\\{\\\\h{4}\\\\}\"), RegExMatch(\"abc\", \"b\"), RegExSearch(\"see 123\", \"\\\\d+\", n));
        Printf(\"%d %d\", n, RegExSearch(\"abc\", \"x\", n, 1));";
    assert_eq!(printed(text, &[]), "1 0 4 3 -1");
}

#[test]
fn checksums_go_over_the_file_and_over_bytes_of_the_template()
{
    each_printed(
        &[
            ("X", "Checksum(CHECKSUM_CRC16, 0, 9)", "BB3D"),
            ("X", "Checksum(CHECKSUM_CRC32, 0, 9, 0x82F63B78, 0xFFFFFFFF)", "E3069283"),
            ("X", "Checksum(CHECKSUM_ADLER32)", "91E01DE"),
            ("d", "Checksum(CHECKSUM_SHORT_BE, 0, 4)", "25702"),
            ("d", "Checksum(CHECKSUM_SUM8, 0, 9)", "221"),
        ],
        b"123456789",
    );
    let text = "
        local string s; local char c[40]; local uchar b[4]; local uchar own[3]; own[0] = 'a'; own[1] = 'b'; own[2] = 'c';
        Printf(\"%d %s\\n\", ChecksumAlgStr(CHECKSUM_MD5, s, 0, 3), s);
        ChecksumAlgArrayStr(CHECKSUM_SHA1, c, own, 3); Printf(\"%s\\n\", c);
        ChecksumAlgArrayBytes(CHECKSUM_CRC32, b, own, 3); Printf(\"%02X%02X\", b[0], b[3]);";
    assert_eq!(printed(text, b"abc"), "32 900150983CD24FB0D6963F7D28E17F72\nA9993E364706816ABA3E25717850C26C9CD0D89D\n35C2");
    assert!(stopped("Checksum(CHECKSUM_MD2);", Dialect::Template, &[1]).message.contains("CHECKSUM_MD2"));
}

#[test]
fn a_text_file_has_lines()
{
    let text = "
        local int i; for (i = 0; i < TextGetNumLines(); i++) Printf(\"%d:%d/%d \", TextLineToAddress(i), TextGetLineSize(i), TextGetLineSize(i, false));
        local char line[20]; Printf(\"%d \", TextReadLine(line, 1, 20, false)); Printf(\"%s %d %d\", line, TextAddressToLine(6), TextAddressToColumn(6));";
    assert_eq!(printed(text, b"one\r\ntwo!\nx"), "0:5/3 5:5/4 10:1/1 4 two! 1 1");
}

#[test]
fn nobody_is_there_to_be_asked()
{
    let text = "
        Printf(\"%d %d %s %d %d\\n\", InputRadioButtonBox(\"Which one?\", \"Pick\", -1, \"First\", \"Second\"), InputNumber(\"T\", \"How many?\", \"12\"),
            InputString(\"T\", \"Who?\", \"me\"), MessageBox(idYes | idNo, \"T\", \"%d of them\", 3) == idNo, GetSelSize());
        SetBackColor(cRed); Printf(\"%X %X\", GetBackColor(), GetForeColor());";
    let outcome = found_template(text, &[]);
    assert_eq!(notes(&outcome).join("\n"), "3 of them\n0 12 me 1 0\nFF FFFFFFFF");
    assert_eq!(warnings(&outcome).len(), 3);
    assert!(outcome.messages.iter().any(|message| return message.level == Level::Warning && message.text.contains("`Which one?`, and `First`")));
}

#[test]
fn colours_for_the_text_of_a_program_are_accepted()
{
    let text = "
        HighlightAllowInstanceSharing(true); local TKeywordList words = HighlightBuildKeywordList(\"if else\", HIGHLIGHT_WHOLEWORD);
        int HighlightLineRealtime(int64 line, wchar_t text[], int fore[], int back[], int count, int flags)
        { local int style = HighlightFindStyle(\"code-comment\"); HighlightApplyStyle(0, 1, style, fore, back, count); return 0; }
        uchar after;";
    assert_eq!(found_template(text, &[1]).fields.len(), 1);
}

#[test]
fn a_json_text_has_its_values_as_fields()
{
    let json = br#"  {"asset": {"version": "2.0", "min": [1, -2.5, true, null]}, "say \"it\"": "a\nb"} "#;
    let text = format!(
        "struct Chunk {{ hex::type::Json<{}> json; }}; Chunk chunk @ 0;
        std::print(\"{{}} {{}} {{}} {{}}\", chunk.json.asset.version, chunk.json.asset.min[1], std::core::member_count(chunk.json.asset.min), std::core::has_member(chunk.json, \"nothing\"));",
        json.len()
    );
    let outcome = found_pattern(&text, json);
    assert_eq!(notes(&outcome), ["2.0 -2.5 4 false"]);
    let version = at(&outcome, "chunk/json/asset/version");
    assert_eq!(json.get(24..29), Some(&b"\"2.0\""[..]));
    assert_eq!((version.at, version.length), (24, 5));
    assert_eq!(at(&outcome, "chunk/json/say \"it\"").shown.as_deref(), Some("a\nb"));
    let fault = stopped("hex::type::Json<4> json @ 0;", Dialect::Pattern, b"{\"a}");
    assert!(fault.message.contains("no JSON"), "{fault}");
}

#[test]
fn odd_values_are_no_reason_to_panic()
{
    for text in [
        "SScanf(); SScanf(\"\", \"\");",
        "local int n; SScanf(\"1\", \"%\", n); SScanf(\"1\", \"%9999999999999d%[\", n, n); SScanf(\"-\", \"%d\", n); SScanf(\"5\", \"%d\", 5); SScanf(\"1\", \"%[^\", n);",
        "SScanf(\"99999999999999999999999999999999999999999999\", \"%d\", 1);",
        "FindAll(\"\"); FindAll(\"a\", 1, 0, 1, 0, 1, 0, 0, -5); FindAll(5); FindAll(\"(\", 1, 0, 2);",
        "FindFirst(\"(?<=\", 1, 0, 2); FindFirst(\"\\\\\", 1, 0, 2);",
        "RegExSearch(\"abc\", \"b*\", 1, 0);",
        "RegExSearch(\"abc\", \"b\", 1, 500000);",
        "ChecksumAlgStr(3); Checksum(99);",
        "local uchar b[2]; ChecksumAlgArrayBytes(CHECKSUM_SHA512, b, b, 0x7FFFFFFFFFFF); ChecksumAlgStr(CHECKSUM_CRC32, b, 2, 0x7FFFFFFFFFFFFFFF);",
        "TextGetLineSize(-1); TextGetLineSize(1000);",
        "TextLineToAddress(0x7FFFFFFFFFFFFFFF); TextAddressToLine(-4);",
        "ConvertBytesToDouble(\"abc\"); ConvertDataToBytes(1);",
        "SwapBytes(); SwapBytes(1.5); SwapBytes(\"abc\"); InputRadioButtonBox();",
        "InputRadioButtonBox(\"a\", \"b\", 0x7FFFFFFFFFFFFFFF); MessageBox(0);",
        "StringToFileTime(\"\u{e9}\", 5, \"\u{e9}\u{e9}yyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyyy\"); GetCurrentDateTime(\"\u{e9}yMdhms\");",
        "FileNameGetPath(\"\"); FileNameGetPath(\"/\", 0); FileNameSetExtension(\".\", \".\");",
    ]
    {
        run(text, Dialect::Template, b"some text\nwith lines");
    }
    for text in [
        "auto a = std::mem::create_section(\"a\"); std::mem::copy_section_to_section(0, 0, a, 0, 1 << 70);",
        "std::mem::copy_section_to_section(5, 0, 6, 0, 10); std::mem::get_section_size(-1);",
        "auto a = std::mem::create_section(\"a\"); u8 x @ 1 << 60 in a;",
        "auto a = std::mem::create_section(\"a\"); u8 x[4] @ 0 in a; x[9] = 1;",
        "while (true) std::mem::create_section(\"a\");",
        "u8 x @ 0 in -1;",
        "hex::type::Json<1 << 50> json @ 0;",
        "struct A { hex::type::Json<addressof(this) + 20> json; }; A a @ 0;",
        "std::print(\"{:{}}\", 1, -5); std::print(\"{:{\", 1);",
        "std::string::at(\"\", 0);",
    ]
    {
        run(text, Dialect::Pattern, &[b'['; 5000]);
    }
}
