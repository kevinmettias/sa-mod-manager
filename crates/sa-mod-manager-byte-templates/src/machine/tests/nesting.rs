use crate::trials::{at, found_pattern, notes, run};
use crate::{Dialect, FieldValue, Includes, RunOptions, Template};

/// So many brackets in one another, and one byte at the end.
fn nested(levels: usize) -> Vec<u8>
{
    let mut bytes = vec![1; levels];
    bytes.push(0);
    return bytes;
}

const LEVELS: &str = "struct Level { u8 more; if (more > 0) Level inner; }; Level level @ 0;";

#[test]
fn a_deep_file_gets_the_stack_that_it_needs()
{
    let bytes = nested(120);
    let outcome = found_pattern(LEVELS, &bytes);
    assert_eq!(outcome.walk().map(|walked| return walked.depth).max(), Some(121));
    // A template may ask to go deeper than usual, and no further than whoever reads the fields can.
    let bytes = nested(400);
    assert!(run(LEVELS, Dialect::Pattern, &bytes).fault.expect("too deep").message.contains("128 deep"));
    let outcome = found_pattern(&format!("#pragma eval_depth 0x10000\n{LEVELS}"), &bytes);
    assert_eq!(outcome.walk().count(), 802);
    let deepest = run(&format!("#pragma eval_depth 0x10000\n{LEVELS}"), Dialect::Pattern, &nested(5000));
    assert!(deepest.fault.expect("no end").message.contains("512 deep"));
}

#[test]
fn the_deepest_fields_there_are_can_be_dropped_on_a_small_stack()
{
    // Each level is a structure, a pointer, an array and its entry.
    let text = "#pragma eval_depth 0x10000\nstruct Level { u16 next; if (next > 0) Level *inner[1] : u16; }; Level level @ 0;";
    // The number of a level is also where the pointer to the next one stands.
    let bytes: Vec<u8> = (1..600_u16).flat_map(|level| return (level * 2).to_le_bytes()).collect();
    let outcome = run(text, Dialect::Pattern, &bytes);
    let depth = outcome.walk().map(|walked| return walked.depth).max().unwrap_or_default();
    assert!(depth > 700, "{depth}");
    std::thread::Builder::new().stack_size(1 << 20).spawn(move || drop(outcome)).expect("a thread").join().expect("no overflow");
}

#[test]
fn an_entry_may_speak_of_those_before_it()
{
    let text = "
        enum Kind : u8 { First = 1, Second = Kind::First << 2, Both = Kind::First | Kind::Second };
        Kind kind @ 0; std::print(\"{} {}\", u8(Kind::Both), kind);";
    assert_eq!(notes(&found_pattern(text, &[4])), ["5 Kind::Second"]);
    let outcome = run("enum Kind : u8 { First = Kind::Second, Second = 1 }; Kind kind @ 0;", Dialect::Pattern, &[4]);
    assert!(outcome.fault.expect("in circles").message.contains("before it"));
}

#[test]
fn a_function_asks_the_structure_that_called_it()
{
    let text = "
        fn left() { return parent.parent.length - ($ - addressof(parent.name)); };
        struct Text { char name[]; char text[left()]; };
        struct Piece { u8 length; Text text; };
        Piece piece @ 0;";
    let outcome = found_pattern(text, b"\x05ab\0xyz");
    assert_eq!((at(&outcome, "piece/text/text").at, at(&outcome, "piece/text/text").length), (4, 2));
}

#[test]
fn an_entry_can_be_kept_in_a_structure()
{
    let text = "
        import type.leb128;
        struct Wide { u8 low; u8 high; } [[transform(\"joined\")]];
        fn joined(auto wide) { return wide.low + wide.high * 100; };
        enum Kind : Wide { Small = 1, Large = 201 };
        enum Long : type::uLEB128 { Far = 300 };
        Kind kinds[2] @ 0; Long long @ 4;
        std::print(\"{} {} {}\", kinds[1] == Kind::Large, long == Long::Far, sizeof(kinds));";
    let outcome = found_pattern(text, &[1, 0, 1, 2, 0xAC, 2]);
    assert_eq!(notes(&outcome), ["true true 4"]);
    assert_eq!((at(&outcome, "kinds/[1]").at, at(&outcome, "kinds/[1]").shown.as_deref()), (2, Some("Kind::Large")));
    assert_eq!((at(&outcome, "long").length, at(&outcome, "long").type_name.as_str()), (2, "Long"));
}

struct Shelf;

impl Includes for Shelf
{
    fn text_of(&self, path: &str) -> Option<String>
    {
        return Some(match path
        {
            "picture.hexpat" => "#pragma endian big\nimport std.mem; const u8 STEP = 2; fn half(u16 x) { return x / STEP; };
                struct Header { u16 width; u8 row[half(width)]; }; Header header @ 0; ",
            "std/mem.pat" => "namespace std::mem { fn size() { return 1000; }; fn own() { return 7; }; }",
            _ => return None,
        }
        .to_string());
    }
}

#[test]
fn a_whole_file_can_be_a_type()
{
    let text = "
        import * from picture as Picture; import std.mem;
        struct Header { u16 count; Picture picture @ 3; u16 behind; };
        Header header @ 0;
        std::print(\"{} {} {} {}\", header.count, header.picture.width, addressof(header.picture.row), header.behind);
        std::print(\"{} {}\", std::mem::size(), std::mem::own());";
    let template = Template::parse(text, Dialect::Pattern, &Shelf).unwrap_or_else(|fault| panic!("{fault}"));
    let outcome = template.run(&[1, 0, 9, 0, 6, 1, 2, 3].as_slice(), &RunOptions::default());
    assert_eq!(outcome.fault, None);
    // The other file begins at 3 for itself, and its order of bytes is only its own. What the
    // library has written and is built in too is the one that is built in.
    assert_eq!(notes(&outcome), ["1 6 5 9", "8 7"]);
    let picture = at(&outcome, "header/picture");
    assert_eq!((picture.at, picture.length, &picture.value), (3, 5, &FieldValue::Group));
    assert_eq!(picture.children.iter().map(|field| return field.name.as_str()).collect::<Vec<_>>(), ["width", "row"]);
}
