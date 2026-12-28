//! The file in which the common memory tool keeps its tables, so that a table from there
//! can be used here and one from here there.

use super::{Choice, Entry, Table};
use crate::place::{MAIN, Names, Place, Start};
use quick_xml::Reader;
use quick_xml::events::{BytesText, Event};
use quick_xml::writer::Writer;
use sa_mod_manager_byte_editing::values::{NumberKind, TextKind, ValueKind};
use std::fmt::Write as _;
use std::io::Cursor;

/// What was read from such a file, and what of it could not be used.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Imported
{
    pub table: Table,
    pub names: Names,
    /// Why a row or the whole file does not do here what it does there.
    pub notes: Vec<String>,
}

/// An element with the text in it and what is below it.
#[derive(Debug, Default)]
struct Node
{
    name: String,
    text: String,
    children: Vec<Node>,
}

impl Node
{
    fn child(&self, name: &str) -> Option<&Self>
    {
        return self.children.iter().find(|child| return child.name == name);
    }

    fn text_of(&self, name: &str) -> Option<&str>
    {
        return self.child(name).map(|child| return child.text.trim());
    }

    fn is_set(&self, name: &str) -> bool
    {
        return self.text_of(name) == Some("1");
    }
}

fn tree(text: &str) -> Result<Node, String>
{
    let refused = |why: &dyn std::fmt::Display| return format!("this is no table: {why}");
    let mut reader = Reader::from_str(text);
    let mut open = vec![Node::default()];
    loop
    {
        let event = reader.read_event().map_err(|fault| return refused(&fault))?;
        let name_of = |name: &[u8]| return String::from_utf8_lossy(name).into_owned();
        match event
        {
            Event::Eof => break,
            Event::Start(start) => open.push(Node { name: name_of(start.name().as_ref()), ..Node::default() }),
            Event::Empty(empty) => {
                let node = Node { name: name_of(empty.name().as_ref()), ..Node::default() };
                open.last_mut().ok_or_else(|| return refused(&"it ends before it begins"))?.children.push(node);
            }
            Event::End(_) => {
                let node = open.pop().filter(|_| return !open.is_empty()).ok_or_else(|| return refused(&"it ends before it begins"))?;
                if let Some(parent) = open.last_mut()
                {
                    parent.children.push(node);
                }
            }
            Event::Text(text) => {
                let text = text.decode().map_err(|fault| return refused(&fault))?;
                open.last_mut().into_iter().for_each(|node| node.text.push_str(&text));
            }
            Event::CData(text) => {
                let text = String::from_utf8_lossy(&text).into_owned();
                open.last_mut().into_iter().for_each(|node| node.text.push_str(&text));
            }
            Event::GeneralRef(name) => {
                let character = match name.resolve_char_ref()
                {
                    Ok(Some(character)) => character,
                    _ => match name.as_ref()
                    {
                        b"lt" => '<',
                        b"gt" => '>',
                        b"amp" => '&',
                        b"quot" => '"',
                        b"apos" => '\'',
                        _ => '\u{FFFD}',
                    },
                };
                open.last_mut().into_iter().for_each(|node| node.text.push(character));
            }
            _ => {}
        }
    }
    let root = open.pop().filter(|_| return open.is_empty()).ok_or_else(|| return refused(&"it is cut short"))?;
    return root.children.into_iter().find(|child| return child.name == "CheatTable").ok_or_else(|| return refused(&"there is no `CheatTable` in it"));
}

/// Read such a file. `program` is what the program is called there, so that a place in it holds under any name.
///
/// # Errors
/// When it is no such file. A row that cannot be used is left out, with a note.
pub fn from_exchange(text: &str, program: &str) -> Result<Imported, String>
{
    let root = tree(text)?;
    let mut imported = Imported::default();
    if let Some(entries) = root.child("CheatEntries")
    {
        import_entries(entries, "", program, &mut imported);
    }
    for symbol in root.child("UserdefinedSymbols").map_or_default(|symbols| return symbols.children.as_slice())
    {
        let place = symbol.text_of("Address").and_then(|text| return Place::parse(text).ok());
        match (symbol.text_of("Name"), place)
        {
            (Some(name), Some(Place { start: Start::Fixed, offset, steps })) if steps.is_empty() => {
                imported.names.insert(name.to_string(), offset.cast_unsigned());
            }
            (name, _) => imported.notes.push(format!("the name `{}` stands for no fixed place", name.unwrap_or_default())),
        }
    }
    if root.text_of("LuaScript").is_some_and(|script| return !script.is_empty())
    {
        imported.notes.push("the table has a Lua script, which is not run here".to_string());
    }
    return Ok(imported);
}

fn import_entries(list: &Node, group: &str, program: &str, imported: &mut Imported)
{
    for node in list.children.iter().filter(|child| return child.name == "CheatEntry")
    {
        let name = node.text_of("Description").unwrap_or_default().trim_matches('"').to_string();
        let is_heading = node.is_set("GroupHeader") || (node.child("Address").is_none() && node.child("AssemblerScript").is_none());
        if !is_heading
        {
            match import_entry(node, &name, group, program)
            {
                Ok(mut entry) => {
                    entry.id = unused_id(&imported.table, &entry.name);
                    imported.table.entries.push(entry);
                }
                Err(why) => imported.notes.push(format!("`{name}` was left out: {why}")),
            }
        }
        if let Some(below) = node.child("CheatEntries")
        {
            let plain = name.replace('/', "-");
            let group = if group.is_empty() { plain } else { format!("{group}/{plain}") };
            import_entries(below, &group, program, imported);
        }
    }
}

/// `infinite_health`, and `infinite_health_2` where there is one.
pub(super) fn unused_id(table: &Table, name: &str) -> String
{
    let words = name.to_lowercase().replace(|character: char| return !character.is_alphanumeric(), " ");
    let plain = words.split_whitespace().collect::<Vec<_>>().join("_");
    let plain = if plain.is_empty() { "row".to_string() } else { plain };
    let is_free = |id: &String| return table.entries.iter().all(|entry| return entry.id != *id);
    let numbered = (2_u32..).map(|number| return format!("{plain}_{number}"));
    return std::iter::once(plain.clone()).chain(numbered).find(is_free).unwrap_or_default();
}

fn import_entry(node: &Node, name: &str, group: &str, program: &str) -> Result<Entry, String>
{
    let mut entry = Entry { name: name.to_string(), group: group.to_string(), hex: node.is_set("ShowAsHex"), ..Entry::default() };
    if let Some(script) = node.child("AssemblerScript")
    {
        entry.script = Some(script.text.trim().to_string());
        return Ok(entry);
    }
    let is_signed = node.is_set("ShowAsSigned");
    let number = |name: &str| return node.text_of(name).and_then(|text| return text.parse::<u32>().ok());
    // dispatch-table: allow: the names that file format has for its kinds
    let kind = match node.text_of("VariableType").unwrap_or("4 Bytes")
    {
        "Byte" => if is_signed { "i8" } else { "u8" },
        "2 Bytes" => if is_signed { "i16" } else { "u16" },
        "4 Bytes" => if is_signed { "i32" } else { "u32" },
        "8 Bytes" => if is_signed { "i64" } else { "u64" },
        "Float" => "f32",
        "Double" => "f64",
        "String" => {
            let characters = number("Length").unwrap_or(32);
            let is_wide = node.is_set("Unicode");
            entry.length = usize::try_from(characters.saturating_mul(if is_wide { 2 } else { 1 })).ok();
            if is_wide { "utf16" } else { "text" }
        }
        "Array of byte" => {
            entry.length = number("ByteLength").and_then(|length| return usize::try_from(length).ok());
            "hex"
        }
        "Binary" => {
            entry.bits = Some([number("BitStart").unwrap_or(0), number("BitLength").unwrap_or(1)]);
            "u32"
        }
        other => return Err(format!("there is no kind of value `{other}` here")),
    };
    entry.kind = Some(kind.to_string());
    let mut place = Place::parse(node.text_of("Address").unwrap_or_default())?;
    if let Start::Module(module) = &mut place.start
        && module.eq_ignore_ascii_case(program)
    {
        *module = MAIN.to_string();
    }
    // They stand there from the last to the first.
    for offset in node.child("Offsets").map_or_default(|offsets| return offsets.children.as_slice()).iter().rev()
    {
        let text = offset.text.trim();
        let step = Place::parse(text.trim_start_matches('-'))?.offset;
        place.steps.push(if text.starts_with('-') { step.saturating_neg() } else { step });
    }
    entry.at = Some(place.to_string());
    for line in node.text_of("DropDownList").unwrap_or_default().lines()
    {
        if let Some((value, name)) = line.split_once(':')
        {
            let value = if entry.hex { format!("0x{}", value.trim().trim_start_matches("0x")) } else { value.trim().to_string() };
            entry.choices.push(Choice { value, name: name.trim().to_string() });
        }
    }
    entry.check()?;
    return Ok(entry);
}

/// The table as such a file. `program` is the file name of the program.
///
/// # Errors
/// When a row has a place or a kind that cannot be read.
pub fn to_exchange(table: &Table, program: &str) -> Result<String, String>
{
    let mut writer = Writer::new_with_indent(Cursor::new(Vec::new()), b' ', 2);
    let mut groups: Vec<Group> = Vec::new();
    for entry in &table.entries
    {
        let path: Vec<&str> = entry.group.split('/').filter(|part| return !part.is_empty()).collect();
        place_entry(&mut groups, &path, entry);
    }
    let mut number = 0;
    let written = writer.create_element("CheatTable").with_attribute(("CheatEngineTableVersion", "42")).write_inner_content(|writer| {
        writer.create_element("CheatEntries").write_inner_content(|writer| return write_groups(writer, &groups, program, &mut number))?;
        return Ok(());
    });
    written.map_err(|fault| return format!("the table cannot be written: {fault}"))?;
    let bytes = writer.into_inner().into_inner();
    return Ok(format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}\n", String::from_utf8_lossy(&bytes)));
}

/// Rows and headings in the order they are to stand in.
enum Group<'entry>
{
    Entry(&'entry Entry),
    Heading(&'entry str, Vec<Group<'entry>>),
}

fn place_entry<'entry>(groups: &mut Vec<Group<'entry>>, path: &[&'entry str], entry: &'entry Entry)
{
    let Some((first, rest)) = path.split_first() else
    {
        groups.push(Group::Entry(entry));
        return;
    };
    let known = groups.iter().position(|group| return matches!(group, Group::Heading(name, _) if name == first));
    if known.is_none()
    {
        groups.push(Group::Heading(first, Vec::new()));
    }
    let index = known.unwrap_or(groups.len().saturating_sub(1));
    if let Some(Group::Heading(_, below)) = groups.get_mut(index)
    {
        place_entry(below, rest, entry);
    }
}

type Output = Writer<Cursor<Vec<u8>>>;

fn write_groups(writer: &mut Output, groups: &[Group], program: &str, number: &mut u32) -> std::io::Result<()>
{
    for group in groups
    {
        let id = number.to_string();
        *number = number.saturating_add(1);
        writer.create_element("CheatEntry").write_inner_content(|writer| {
            write_text(writer, "ID", &id)?;
            match group
            {
                Group::Entry(entry) => {
                    write_text(writer, "Description", &format!("\"{}\"", entry.name))?;
                    write_entry(writer, entry, program)?;
                }
                Group::Heading(name, below) => {
                    write_text(writer, "Description", &format!("\"{name}\""))?;
                    write_text(writer, "GroupHeader", "1")?;
                    writer.create_element("CheatEntries").write_inner_content(|writer| return write_groups(writer, below, program, number))?;
                }
            }
            return Ok(());
        })?;
    }
    return Ok(());
}

fn write_text(writer: &mut Output, name: &str, text: &str) -> std::io::Result<()>
{
    writer.create_element(name).write_text_content(BytesText::new(text))?;
    return Ok(());
}

fn write_entry(writer: &mut Output, entry: &Entry, program: &str) -> std::io::Result<()>
{
    let refused = |why: String| return std::io::Error::other(format!("`{}`: {why}", entry.name));
    if let Some(script) = &entry.script
    {
        write_text(writer, "VariableType", "Auto Assembler Script")?;
        return write_text(writer, "AssemblerScript", script);
    }
    let value = entry.value().map_err(refused)?;
    if !entry.choices.is_empty()
    {
        let lines = entry.choices.iter().fold(String::new(), |mut lines, choice| {
            let value = if entry.hex { choice.value.trim_start_matches("0x") } else { &choice.value };
            let _ = writeln!(lines, "{value}:{}", choice.name);
            return lines;
        });
        write_text(writer, "DropDownList", lines.trim_end())?;
    }
    if entry.hex
    {
        write_text(writer, "ShowAsHex", "1")?;
    }
    if matches!(value.kind, ValueKind::Number(number, _) if number.is_signed() && !number.is_real())
    {
        write_text(writer, "ShowAsSigned", "1")?;
    }
    let length = value.length.to_string();
    if let Some([from, count]) = entry.bits
    {
        write_text(writer, "VariableType", "Binary")?;
        write_text(writer, "BitStart", &from.to_string())?;
        write_text(writer, "BitLength", &count.to_string())?;
    }
    else
    {
        let name = match value.kind
        {
            ValueKind::Number(NumberKind::U8 | NumberKind::I8, _) => "Byte",
            ValueKind::Number(NumberKind::U16 | NumberKind::I16, _) => "2 Bytes",
            ValueKind::Number(NumberKind::U64 | NumberKind::I64, _) => "8 Bytes",
            ValueKind::Number(NumberKind::F32, _) => "Float",
            ValueKind::Number(NumberKind::F64, _) => "Double",
            ValueKind::Number(NumberKind::U32 | NumberKind::I32, _) => "4 Bytes",
            ValueKind::Number(other, _) => return Err(refused(format!("that file has no {}", other.id()))),
            ValueKind::Text(_) => "String",
            ValueKind::Bytes => "Array of byte",
        };
        write_text(writer, "VariableType", name)?;
    }
    match value.kind
    {
        ValueKind::Text(kind) => {
            let is_wide = matches!(kind, TextKind::Utf16 | TextKind::Utf16Big);
            write_text(writer, "Length", &(if is_wide { value.length / 2 } else { value.length }).to_string())?;
            write_text(writer, "Unicode", if is_wide { "1" } else { "0" })?;
            write_text(writer, "ZeroTerminate", "1")?;
        }
        ValueKind::Bytes => write_text(writer, "ByteLength", &length)?,
        ValueKind::Number(..) => {}
    }
    let mut start = Place { steps: Vec::new(), ..value.place.clone() };
    if start.start == Start::Module(MAIN.to_string())
    {
        start.start = Start::Module(program.to_string());
    }
    write_text(writer, "Address", &start.to_string().replace("0x", ""))?;
    if value.place.steps.is_empty()
    {
        return Ok(());
    }
    writer.create_element("Offsets").write_inner_content(|writer| {
        for step in value.place.steps.iter().rev()
        {
            let sign = if *step < 0 { "-" } else { "" };
            write_text(writer, "Offset", &format!("{sign}{:X}", step.unsigned_abs()))?;
        }
        return Ok(());
    })?;
    return Ok(());
}
