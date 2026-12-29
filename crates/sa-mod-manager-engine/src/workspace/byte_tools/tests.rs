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
    let pattern = exported_template(&layout(), "hexpat").expect("a pattern file");
    assert!(pattern.contains("s32 f_player_money @ 0x4 [[name(\"player.money\")"), "{pattern}");
    assert!(pattern.contains("float f_player_money_1 @ 0x10"), "a name is taken once: {pattern}");
    assert!(pattern.contains("u32 f_player_flags @ 0x8 [[name(\"player.flags\"), comment(\"a 'flag' or two; bits 2 to 4\")"), "{pattern}");
    assert!(pattern.contains("char16 f_name[8] @ 0x14"), "{pattern}");
    assert!(!pattern.contains("slot"), "what stands in the name of the file has no place in it");
    let binary = exported_template(&layout(), "bt").expect("a binary template");
    assert!(binary.contains("LittleEndian();") && binary.contains("FSeek(0x4); int f_player_money <name=\"player.money\""), "{binary}");
    assert!(exported_template(&layout(), "xml").is_err());
}
