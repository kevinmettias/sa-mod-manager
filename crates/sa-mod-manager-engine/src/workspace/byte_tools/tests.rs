use crate::capabilities::byte_tools::parse_byte_tools;
use crate::capabilities::save_layout::annotated::{AnnotatedField, BitRange, Confidence, Endian, FieldType};
use super::*;

const TOOLS: &str = r#"
[[tool]]
id = "plain"
name = "Plain"
programs = ["C:/nowhere/tool.exe"]
file = ["{file}"]

[[tool]]
id = "deep"
name = "Deep"
programs = ["C:/nowhere/tool.exe"]
file = ["{file}"]
place = ["--at", "{place}"]
template = ["--run", "{template}"]
template_format = "hexpat"

[[tool]]
id = "tables"
name = "Tables"
programs = ["C:/nowhere/tool.exe"]
table = ["{table}"]
"#;

fn tools(here: &[&str]) -> Vec<FoundTool>
{
    let known = parse_byte_tools(TOOLS).expect("the tools are described well");
    let found = known.into_iter().map(|tool| {
        let program = here.contains(&tool.id.as_str()).then(|| return PathBuf::from(format!("C:/tools/{}.exe", tool.id)));
        return FoundTool { tool, program };
    });
    return found.collect();
}

fn chosen(here: &[&str], request: &ToolRequest<'_>) -> Result<String, String>
{
    return tool_for(tools(here), request).map(|(tool, _)| return tool.id).map_err(|why| return why.to_string());
}

#[test]
fn the_tool_that_can_be_told_the_most_is_taken()
{
    let file = Path::new("save.b");
    let plain = ToolRequest { file: Some(file), ..ToolRequest::default() };
    assert_eq!(chosen(&["plain", "deep"], &plain), Ok("plain".to_string()));
    let at_a_place = ToolRequest { place: Some(16), ..plain };
    assert_eq!(chosen(&["plain", "deep"], &at_a_place), Ok("deep".to_string()));
    assert_eq!(chosen(&["plain"], &at_a_place), Ok("plain".to_string()), "better than none");
    let table = ToolRequest { table: Some(file), ..ToolRequest::default() };
    assert_eq!(chosen(&["plain", "deep", "tables"], &table), Ok("tables".to_string()));
}

#[test]
fn a_tool_that_is_missing_is_said_by_its_name_and_how_to_name_it()
{
    let asked = ToolRequest { tool: Some("deep"), ..ToolRequest::default() };
    let why = chosen(&[], &asked).expect_err("it is not here");
    assert!(why.contains("Deep") && why.contains("hex tools --set deep"), "{why}");
    let why = chosen(&[], &ToolRequest { tool: Some("other"), ..ToolRequest::default() }).expect_err("nobody knows it");
    assert!(why.contains("plain, deep, tables"), "{why}");
    assert!(chosen(&[], &ToolRequest::default()).is_err());
}

fn field(path: &str, offset: usize, length: usize, kind: FieldType) -> AnnotatedField
{
    return AnnotatedField {
        path: path.to_string(),
        offset,
        length,
        kind,
        raw_bytes: vec![0; length],
        value: serde_json::Value::Null,
        scale: None,
        unit: String::new(),
        category: String::new(),
        description: String::new(),
        confidence: Confidence::Unknown,
        source: String::new(),
        edit: None,
        closed_by: None,
        in_file_name: false,
        bits: None,
    };
}

fn layout() -> AnnotatedLayout
{
    let bits = AnnotatedField { bits: Some(BitRange { from: 2, count: 3 }), description: "a \"flag\"\nor two".to_string(), ..field("player.flags", 8, 4, FieldType::Bits) };
    return AnnotatedLayout {
        format: "made-up".to_string(),
        endian: Endian::Little,
        file_size: 64,
        struct_size: None,
        package: None,
        anchors: Vec::new(),
        fields: vec![
            field("player.money", 4, 4, FieldType::I32),
            bits,
            field("player-money", 16, 4, FieldType::F32),
            field("name", 20, 16, FieldType::Utf16le),
            AnnotatedField { in_file_name: true, ..field("slot", 0, 1, FieldType::Ascii) },
        ],
        arrays: Vec::new(),
        regions: Vec::new(),
        checksum: None,
        unmapped_ranges: Vec::new(),
        lists_every_field: true,
        written_along: Vec::new(),
        is_not_whole: false,
    };
}

#[test]
fn the_fields_of_a_save_become_a_template_of_either_language()
{
    let pattern = exported_template(&layout(), "hexpat", &Vec::<u8>::new()).expect("a pattern file");
    assert!(pattern.contains("s32 f_player_money @ 0x4 [[name(\"player.money\")"), "{pattern}");
    assert!(pattern.contains("float f_player_money_1 @ 0x10"), "a name is taken once: {pattern}");
    assert!(pattern.contains("u32 f_player_flags @ 0x8 [[name(\"player.flags\"), comment(\"a 'flag' or two; bits 2 to 4\")"), "{pattern}");
    assert!(pattern.contains("char16 f_name[8] @ 0x14"), "{pattern}");
    assert!(!pattern.contains("slot"), "what stands in the name of the file has no place in it");
    let binary = exported_template(&layout(), "bt", &Vec::<u8>::new()).expect("a binary template");
    assert!(binary.contains("LittleEndian();") && binary.contains("FSeek(0x4); int f_player_money <name=\"player.money\""), "{binary}");
    assert!(exported_template(&layout(), "xml", &Vec::<u8>::new()).is_err());
}

/// Two numbers, one of them with its highest byte first, a text and a number that a layout has no type for.
fn notes() -> Vec<crate::workspace::byte_files::ByteNote>
{
    let noted = |name: &str, at: u64, kind: &str, length: Option<u64>| {
        return crate::workspace::byte_files::ByteNote::new(name, at, kind, length).expect("a note");
    };
    return vec![noted("money", 0, "i32", None), noted("rank \"big\"", 4, "u16be", None), noted("name", 6, "text", Some(4)), noted("time", 10, "u64", None)];
}

#[test]
fn notes_go_out_as_templates_that_find_the_same_values()
{
    use crate::workspace::byte_tools::exported_notes;
    use sa_mod_manager_byte_templates::{Dialect, NoIncludes, RunOptions, Template};
    let bytes = [&1500_i32.to_le_bytes()[..], &7_u16.to_be_bytes(), b"Carl", &99_u64.to_le_bytes()].concat();
    for (format, dialect) in [("hexpat", Dialect::Pattern), ("bt", Dialect::Template)]
    {
        let text = exported_notes(&notes(), &[], format, &bytes).expect("a template");
        let template = Template::parse(&text, dialect, &NoIncludes).unwrap_or_else(|why| panic!("{why}\n{text}"));
        let outcome = template.run(&bytes, &RunOptions::default());
        assert!(outcome.fault.is_none(), "{format}: {:?}\n{text}", outcome.fault);
        let found: Vec<_> = outcome.fields.iter().map(|field| return (field.at, field.shown_value(&bytes))).collect();
        let found: Vec<_> = found.iter().map(|(at, value)| return (*at, value.trim_matches('"'))).collect();
        assert_eq!(found, [(0, "1500"), (4, "7"), (6, "Carl"), (10, "99")], "{format}\n{text}");
    }
    assert!(exported_notes(&notes(), &[], "xml", &bytes).is_err());
}

#[test]
fn notes_go_out_as_fields_that_a_package_can_have()
{
    use crate::capabilities::save_layout::parse_save_layout;
    let fields = crate::workspace::byte_tools::exported_notes(&notes(), &[], "layout", &Vec::<u8>::new()).expect("fields");
    let text = format!("[[format]]\nid = \"made-up\"\nmatch = {{ name_glob = \"*.sav\", size = 18 }}\nendian = \"little\"\n\n{fields}");
    let layout = parse_save_layout(&text).unwrap_or_else(|why| panic!("{why}\n{text}"));
    let bytes = [&1500_i32.to_le_bytes()[..], &7_u16.to_be_bytes(), b"Carl", &99_u64.to_le_bytes()].concat();
    let read = layout.formats()[0].interpret(&bytes).expect("the save is read");
    let read: Vec<_> = read.fields.iter().map(|field| return (field.path.as_str(), field.offset, field.length)).collect();
    assert_eq!(read, [("money", 0, 4), ("rank 'big'", 4, 2), ("name", 6, 4), ("time", 10, 8)]);
}

#[test]
fn a_note_is_as_long_as_what_it_is_read_as()
{
    use crate::workspace::byte_files::ByteNote;
    assert_eq!(ByteNote::new("money", 8, "f32", Some(100)).expect("a note").place(), 8..12, "a number has its own length");
    assert!(ByteNote::new("name", 8, "text", None).is_err(), "a text has none");
    assert!(ByteNote::new(" ", 8, "i32", None).is_err() && ByteNote::new("x", 8, "i33", None).is_err());
    let bytes = vec![b'a'; 100];
    let long = ByteNote::new("name", 0, "text", Some(100)).expect("a note").value(&bytes).expect("it is there");
    assert!(long.ends_with('…') && long.len() < 80, "{long}");
    assert_eq!(ByteNote::new("money", 98, "i32", None).expect("a note").value(&bytes), None, "behind the end");
}

/// Three cars of twelve bytes behind a head of four: a number, a text, a number with its highest byte first, and one
/// that nobody knows yet.
fn cars() -> (Vec<u8>, crate::workspace::byte_files::NotedList)
{
    let mut bytes = vec![9; 4];
    for (number, name) in [(400_u16, b"bus "), (411, b"inf\0"), (522, b"nrg\0")]
    {
        bytes.extend(number.to_le_bytes());
        bytes.extend(name);
        bytes.extend(number.to_be_bytes());
        bytes.extend([1, 2, 3, 4]);
    }
    let column = |offset: usize, length: usize, kind: &str, name: &str| return crate::workspace::byte_files::NotedColumn { offset, length, kind: kind.to_string(), name: name.to_string() };
    let columns = vec![column(0, 2, "u16", "model"), column(2, 4, "text", "short name"), column(6, 2, "u16be", "again"), column(8, 4, "hex", "")];
    return (bytes, crate::workspace::byte_files::NotedList { name: "garage.cars".to_string(), at: 4, length: 12, count: 3, columns });
}

#[test]
fn a_list_goes_out_as_a_template_that_names_its_values()
{
    use sa_mod_manager_byte_templates::{Dialect, NoIncludes, RunOptions, Template};
    let (bytes, list) = cars();
    for (format, dialect) in [("hexpat", Dialect::Pattern), ("bt", Dialect::Template)]
    {
        let text = crate::workspace::byte_tools::exported_notes(&notes()[..1], std::slice::from_ref(&list), format, &bytes).expect("a template");
        let template = Template::parse(&text, dialect, &NoIncludes).unwrap_or_else(|why| panic!("{why}\n{text}"));
        let outcome = template.run(&bytes, &RunOptions::default());
        assert!(outcome.fault.is_none(), "{format}: {:?}\n{text}", outcome.fault);
        let value = |name: &str| return outcome.named(name).pop().map(|(whole, field)| return (whole, field.at, field.typed_value(&bytes).unwrap_or_default()));
        assert_eq!(value("model").map(|(whole, ..)| return whole), Some("garage.cars[2].model".to_string()), "{format}\n{text}");
        assert_eq!(value("cars[1].short name"), Some(("garage.cars[1].short name".to_string(), 18, "inf".to_string())), "{format}");
        assert_eq!(value("cars[2].again"), Some(("garage.cars[2].again".to_string(), 34, "522".to_string())), "{format}");
        assert!(value("cars[0].at_8").is_some(), "{format}");
    }
}

#[test]
fn a_list_goes_out_as_one_that_a_package_can_have()
{
    use crate::capabilities::save_layout::parse_save_layout;
    let (bytes, list) = cars();
    let fields = crate::workspace::byte_tools::exported_notes(&[], &[list], "layout", &bytes).expect("fields");
    let text = format!("[[format]]\nid = \"made-up\"\nmatch = {{ name_glob = \"*.sav\", size = 40 }}\nendian = \"little\"\n\n{fields}");
    let layout = parse_save_layout(&text).unwrap_or_else(|why| panic!("{why}\n{text}"));
    let read = layout.formats()[0].interpret(&bytes).expect("the save is read");
    let read: Vec<_> = read.fields.iter().filter(|field| return field.path.ends_with("model")).map(|field| return (field.path.as_str(), field.offset, field.value.to_string())).collect();
    assert_eq!(read, [("garage.cars[0].model", 4, "400".to_string()), ("garage.cars[1].model", 16, "411".to_string()), ("garage.cars[2].model", 28, "522".to_string())]);
}

/// A save of parts with a mark before each. The first part is as long as it is told, and two men stand in the fourth.
fn parted(first: usize, health: u16) -> Vec<u8>
{
    let part = |bytes: Vec<u8>| return [b"BLOCK".to_vec(), bytes].concat();
    let men = [vec![7; 3], health.to_le_bytes().to_vec(), vec![1, 0], 60_u16.to_le_bytes().to_vec(), vec![2, 0]].concat();
    return [part(vec![1; first]), part(Vec::new()), part(vec![2; 9]), part(men), part(vec![3; 30])].concat();
}

#[test]
fn places_are_counted_from_the_marks_of_a_save_so_that_the_next_one_is_read_too()
{
    use crate::workspace::byte_files::{ByteNote, NotedColumn, NotedList};
    use sa_mod_manager_byte_templates::{Dialect, NoIncludes, RunOptions, Template};
    let (one, two) = (parted(10, 100), parted(57, 90));
    let at = 10 + 5 + 5 + 9 + 5 * 2 + 3;
    let column = |offset: usize, name: &str| return NotedColumn { offset, length: 2, kind: "u16".to_string(), name: name.to_string() };
    let list = NotedList { name: "men".to_string(), at, length: 4, count: 2, columns: vec![column(0, "health"), column(2, "gang")] };
    let note = ByteNote::new("version", 6, "u8", None).expect("a note");
    let written = |format: &str| return crate::workspace::byte_tools::exported_notes(std::slice::from_ref(&note), std::slice::from_ref(&list), format, &one).expect("written");
    for (format, dialect) in [("hexpat", Dialect::Pattern), ("bt", Dialect::Template)]
    {
        let text = written(format);
        let template = Template::parse(&text, dialect, &NoIncludes).unwrap_or_else(|why| panic!("{why}\n{text}"));
        for (bytes, health) in [(&one, "100"), (&two, "90")]
        {
            let outcome = template.run(bytes, &RunOptions::default());
            assert!(outcome.fault.is_none(), "{format}: {:?}\n{text}", outcome.fault);
            let value = |name: &str| return outcome.named(name).pop().and_then(|(_, field)| return field.typed_value(bytes));
            assert_eq!((value("men[0].health").as_deref(), value("men[1].gang").as_deref(), value("version").as_deref()), (Some(health), Some("2"), Some("1")), "{format}\n{text}");
        }
    }
    let text = format!("[[format]]\nid = \"made-up\"\nmatch = {{ name_glob = \"*.sav\" }}\nendian = \"little\"\n\n{}", written("layout"));
    let layout = crate::capabilities::save_layout::parse_save_layout(&text).unwrap_or_else(|why| panic!("{why}\n{text}"));
    for (bytes, health) in [(&one, "100"), (&two, "90")]
    {
        let read = layout.formats()[0].interpret(bytes).expect("the save is read");
        let field = read.fields.iter().find(|field| return field.path == "men[0].health").expect("the health");
        assert_eq!(field.value.to_string(), health, "{text}");
    }
}
