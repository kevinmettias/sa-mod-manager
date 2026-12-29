//! The notes about a file, written so that they are of use for other files like it: as a template, or as
//! the fields of a save layout, from which the manager shows and edits a save.

use crate::prelude::{AppError, BTreeSet};
use crate::workspace::byte_files::{ByteNote, NotedColumn, NotedList};
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, TextKind, ValueKind};
use std::fmt::Write;
use super::counted_places::CountedPlaces;
use super::exported_template::{identifier, quoted};

/// The names of a kind in the three languages. A row has a count behind it.
struct Names
{
    pattern: &'static str,
    binary: &'static str,
    /// The language of save layouts has no name for some.
    layout: Option<&'static str>,
    row: Option<u64>,
    is_big: bool,
}

fn names_of(kind: &str, length: u64) -> Result<Names, AppError>
{
    let kind = ValueKind::parse(kind).map_err(AppError::Usage)?;
    let is_big = matches!(kind, ValueKind::Number(_, Endian::Big) | ValueKind::Text(TextKind::Utf16Big));
    let bytes = ("u8", "uchar", None, Some(length));
    let (pattern, binary, layout, row) = match kind
    {
        ValueKind::Number(number, _) => match number
        {
            NumberKind::U8 => ("u8", "uchar", Some("u8"), None),
            NumberKind::I8 => ("s8", "char", Some("i8"), None),
            NumberKind::U16 => ("u16", "ushort", Some("u16"), None),
            NumberKind::I16 => ("s16", "short", Some("i16"), None),
            NumberKind::U32 => ("u32", "uint", Some("u32"), None),
            NumberKind::I32 => ("s32", "int", Some("i32"), None),
            NumberKind::U64 => ("u64", "uint64", None, None),
            NumberKind::I64 => ("s64", "int64", None, None),
            NumberKind::F32 => ("float", "float", Some("f32"), None),
            NumberKind::F64 => ("double", "double", None, None),
            NumberKind::U24 | NumberKind::I24 | NumberKind::F16 => bytes,
        },
        ValueKind::Text(TextKind::Utf8 | TextKind::Latin) => ("char", "char", Some("ascii"), Some(length)),
        ValueKind::Text(TextKind::Utf16 | TextKind::Utf16Big) => ("char16", "wchar_t", Some("utf16le"), length.checked_div(2)),
        ValueKind::Bytes => bytes,
    };
    return Ok(Names { pattern, binary, layout, row, is_big });
}

fn line_of(note: &ByteNote, format: &str, taken: &mut BTreeSet<String>, places: &mut CountedPlaces) -> Result<String, AppError>
{
    let Names { pattern, binary, layout, row, is_big } = names_of(&note.kind, note.length)?;
    let row = row.map(|count| return format!("[{count}]")).unwrap_or_default();
    let (shown, words) = (quoted(&note.name), quoted(&note.words));
    return Ok(match format
    {
        "hexpat" => {
            let order = if is_big { "be " } else { "" };
            format!("{order}{pattern} {}{row} @ {} [[name({shown}), comment({words})]];\n", identifier(&note.name, taken), places.in_template(note.at))
        }
        "bt" => {
            let (before, after) = if is_big { ("BigEndian(); ", " LittleEndian();") } else { ("", "") };
            format!("{before}FSeek({}); {binary} {}{row} <name={shown}, comment={words}>;{after}\n", places.in_template(note.at), identifier(&note.name, taken))
        }
        _ => {
            // A layout has one order of bytes for the whole save, so what stands in the other one goes in as bytes.
            let kind = layout.filter(|_| return !is_big);
            let length = if row.is_empty() && kind.is_some() { String::new() } else { format!("length = {}\n", note.length) };
            let read_as = if kind.is_none() && note.kind != "hex" { format!("# Read here as {}.\n", note.kind) } else { String::new() };
            format!(
                "{read_as}[[format.field]]\npath = {shown}\nat = {}\ntype = \"{}\"\n{length}description = {words}\nconfidence = \"inferred\"\n\n",
                places.in_layout(note.at),
                kind.unwrap_or("bytes")
            )
        }
    });
}

/// What stands in a record at one place, as a member of a structure.
fn member_of(column: &NotedColumn, is_pattern: bool, taken: &mut BTreeSet<String>) -> Result<String, AppError>
{
    let Names { pattern, binary, row, is_big, .. } = names_of(&column.kind, u64::try_from(column.length).unwrap_or(u64::MAX))?;
    let row = row.map(|count| return format!("[{count}]")).unwrap_or_default();
    let shown = name_of(column);
    let (name, shown) = (identifier(&shown, taken), quoted(&shown));
    return Ok(match (is_pattern, is_big)
    {
        (true, _) => format!("    {}{pattern} {name}{row} [[name({shown})]];\n", if is_big { "be " } else { "" }),
        (false, true) => format!("    BigEndian(); {binary} {name}{row} <name={shown}>; LittleEndian();\n"),
        (false, false) => format!("    {binary} {name}{row} <name={shown}>;\n"),
    });
}

/// A column without a name is called by its place.
fn name_of(column: &NotedColumn) -> String
{
    return if column.name.is_empty() { format!("at_{:X}", column.offset) } else { column.name.clone() };
}

fn list_of(list: &NotedList, format: &str, taken: &mut BTreeSet<String>, places: &mut CountedPlaces) -> Result<String, AppError>
{
    let shown = quoted(&list.name);
    if format == "layout"
    {
        // Only what has a name says anything to somebody who reads the save, unless nothing has one.
        let is_named = list.columns.iter().any(|column| return !column.name.is_empty());
        let columns = list.columns.iter().filter(|column| return !is_named || !column.name.is_empty());
        let fields: Result<Vec<String>, AppError> = columns.map(|column| {
            let Names { layout, row, is_big, .. } = names_of(&column.kind, u64::try_from(column.length).unwrap_or(u64::MAX))?;
            let kind = layout.filter(|_| return !is_big);
            let length = if row.is_none() && kind.is_some() { String::new() } else { format!(", length = {}", column.length) };
            return Ok(format!("{{ path = {}, at = 0x{:X}, type = \"{}\"{length} }}", quoted(&name_of(column)), column.offset, kind.unwrap_or("bytes")));
        }).collect();
        return Ok(format!("[[format.array]]\npath = {shown}\nat = {}\ncount = {}\nstride = {}\nelement = {{ fields = [ {} ] }}\n\n", places.in_layout(list.at), list.count, list.length, fields?.join(", ")));
    }
    let is_pattern = format == "hexpat";
    let record = identifier(&format!("{} record", list.name), taken);
    let mut own = BTreeSet::new();
    let members: Result<String, AppError> = list.columns.iter().map(|column| return member_of(column, is_pattern, &mut own)).collect();
    let members = members?;
    let name = identifier(&list.name, taken);
    return Ok(if is_pattern
    {
        format!("struct {record}\n{{\n{members}}};\n{record} {name}[{}] @ {} [[name({shown})]];\n", list.count, places.in_template(list.at))
    }
    else
    {
        format!("typedef struct\n{{\n{members}}} {record};\nFSeek({}); {record} {name}[{}] <name={shown}>;\n", places.in_template(list.at), list.count)
    });
}

/// Write notes and lists as a template, `hexpat` or `bt`, or as the fields of a `save-layout.toml`, `layout`. In a file
/// that has marks the places are counted from those.
pub fn exported_notes(notes: &[ByteNote], lists: &[NotedList], format: &str, source: &dyn ByteSource) -> Result<String, AppError>
{
    let head = match format
    {
        "hexpat" => "// Notes about a file, written by SA Mod Manager.\n#pragma endian little\n\n",
        "bt" => "// Notes about a file, written by SA Mod Manager.\nLittleEndian();\n\n",
        "layout" => "# Notes about a save, for the [[format]] of a save-layout.toml. A field can be edited once its confidence\n# is \"verified\" and it has the limits of an `edit`.\n\n",
        other => return Err(AppError::Usage(format!("notes are written as hexpat, bt or layout, not as {other}"))),
    };
    let (mut text, mut places) = (String::new(), CountedPlaces::of(source));
    let mut taken = BTreeSet::new();
    for note in notes
    {
        write!(text, "{}", line_of(note, format, &mut taken, &mut places)?).map_err(|err| return AppError::Tool(format!("write the notes: {err}")))?;
    }
    for list in lists
    {
        write!(text, "{}", list_of(list, format, &mut taken, &mut places)?).map_err(|err| return AppError::Tool(format!("write the notes: {err}")))?;
    }
    return Ok(format!("{head}{}{text}", places.head(format)));
}
