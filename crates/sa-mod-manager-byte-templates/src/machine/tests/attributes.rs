//! How a template dresses its fields.

use crate::trials::{at, found_pattern, found_template, notes, shown, warnings};

#[test]
fn a_pattern_says_how_its_fields_look()
{
    let bytes = [7, 9, 1, 2, 3, 4, 5, 6];
    let text = "
        fn doubled(auto value) { return std::format(\"{}!\", value * 2); };
        fn pair(ref auto pair) { return std::format(\"{}/{}\", pair.a, pair.b); };
        struct Pair { u8 a [[color(\"FF8000\"), name(\"first\")]]; u8 b [[comment(\"second of them\")]]; } [[format(\"pair\")]];
        Pair pair @ 0;
        u8 value @ 0 [[format(\"doubled\")]];
        u8 changed @ 1 [[transform(\"doubled\")]];
        u8 unseen @ 1 [[hidden]];
        struct Held { u8 x; } [[single_color, sealed, static, hex::spec(1)]];
        struct Flat { Held held [[inline]]; u8 y; };
        Flat flat @ 2;";
    let outcome = found_pattern(text, &bytes);
    let first = at(&outcome, "pair/first");
    assert_eq!((first.color, first.at), (Some([0xFF, 0x80, 0]), 0));
    assert_eq!(at(&outcome, "pair/b").comment.as_deref(), Some("second of them"));
    assert_eq!(shown(&outcome, "pair", &bytes), "7/9");
    assert_eq!(shown(&outcome, "value", &bytes), "14!");
    assert_eq!(shown(&outcome, "changed", &bytes), "18!");
    assert!(at(&outcome, "unseen").is_hidden);
    assert_eq!(at(&outcome, "flat").children.iter().map(|field| return field.name.as_str()).collect::<Vec<_>>(), ["x", "y"]);
}

#[test]
fn a_pattern_says_what_room_its_fields_take()
{
    let text = "
        struct Fixed { u8 a; u8 b; } [[fixed_size(6)]];
        struct Two { u8 x [[no_unique_address]]; u16 y; };
        struct Kept { u8 x; u32 sum = x + 1 [[export]]; };
        Fixed fixed[2] @ 0; Two two @ 0; Kept kept @ 0;
        struct Small { u32 a; } [[fixed_size(2)]];
        try { Small small @ 0; std::print(\"it went\"); } catch { std::warning(\"too large\"); }";
    let bytes = [5; 16];
    let outcome = found_pattern(text, &bytes);
    assert_eq!(at(&outcome, "fixed/[1]").at, 6);
    assert_eq!(at(&outcome, "fixed").length, 12);
    assert_eq!((at(&outcome, "two/x").at, at(&outcome, "two/y").at), (0, 0));
    assert_eq!(shown(&outcome, "kept/sum", &bytes), "6");
    assert_eq!(warnings(&outcome), ["too large"]);
}

#[test]
fn a_pattern_shows_its_fields_when_all_of_them_are_there()
{
    let text = "
        namespace own { using Late; fn show(ref auto entry) { return std::format(\"{}={}\", names.all[entry.index].text, entry.index); }; fn hex(auto x) { return std::format(\"0x{:0{}X}\", x, 4); }; }
        struct Late { char text[2]; };
        struct Entry { u8 index; } [[format(\"own::show\")]];
        using Hex = u8 [[format(\"own::hex\")]];
        struct Names { own::Late all[2]; };
        struct Head { char title[2]; Entry entry [[name(this.title)]]; u8 same [[color(std::format(\"{:06X}\", this)), single_color]]; Hex row[2]; };
        Head head @ 0; Names names @ 6; std::print(\"{}\", head.entry);";
    let outcome = found_pattern(text, b"ab\x01\x05\x07\x08c\0de");
    // Its text is made at once when somebody wants it, and at the end otherwise.
    assert_eq!(notes(&outcome), ["de=1"]);
    assert_eq!(warnings(&outcome), Vec::<&str>::new());
    assert_eq!(at(&outcome, "head/ab").shown.as_deref(), Some("de=1"));
    assert_eq!(at(&outcome, "head/same").color, Some([0, 0, 5]));
    assert_eq!(at(&outcome, "head/row").shown.as_deref(), Some("[ 0x0007, 0x0008 ]"));
}

#[test]
fn a_template_says_how_its_fields_look()
{
    let bytes = [16, 0, 0, 0, 200, 1, 65, 66];
    let text = "
        string ShowSize(uint &size) { string s; SPrintf(s, \"%d bytes\", size); return s; }
        string ShowPart(Part &part) { return part.kind == 200 ? \"big\" : \"small\"; }
        SetBackColor(cRed);
        uint size <format=hex, read=ShowSize, comment=\"of it all\">;
        SetBackColor(cNone);
        typedef struct { uchar kind; uchar flag <hidden=true>; } Part <read=ShowPart, bgcolor=0x00FF00>;
        Part part <name=\"The part\">;
        char text[2] <bgcolor=0xFF0000, open=true, size=2>;
        FSeek(0); uint other <format=hex>; FSeek(4); uchar octal <format=octal>;";
    let outcome = found_template(text, &bytes);
    let size = at(&outcome, "size");
    // The colours of the 010 Editor are blue, green and red from the top down.
    assert_eq!((size.color, size.comment.as_deref()), (Some([0xFF, 0, 0]), Some("of it all")));
    assert_eq!(shown(&outcome, "size", &bytes), "16 bytes");
    assert_eq!(shown(&outcome, "The part", &bytes), "big");
    assert!(at(&outcome, "The part/flag").is_hidden);
    assert_eq!(at(&outcome, "text").color, Some([0, 0, 0xFF]));
    assert_eq!(shown(&outcome, "other", &bytes), "0x10");
    assert_eq!(shown(&outcome, "octal", &bytes), "0o310");
}

#[test]
fn a_text_that_cannot_be_shown_is_only_warned_about()
{
    let outcome = found_pattern("fn broken(auto x) { return x.nothing; }; u8 a @ 0 [[format(\"broken\")]]; u8 b @ 1;", &[1, 2]);
    assert_eq!(outcome.fields.len(), 2);
    assert_eq!(warnings(&outcome).len(), 1);
    let outcome = found_pattern("u8 a @ 0 [[format(\"not_there\"), color(\"what\")]];", &[1, 2]);
    assert_eq!(warnings(&outcome).len(), 2, "{:?}", outcome.messages);
}
