//! The notes about a file, written so that they are of use for other files like it: as a template, or as
//! the fields of a save layout, from which the manager shows and edits a save.

use crate::prelude::{AppError, BTreeSet};
use crate::workspace::byte_files::ByteNote;
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, TextKind, ValueKind};
use std::fmt::Write;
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

fn names_of(note: &ByteNote) -> Result<Names, AppError>
{
    let kind = ValueKind::parse(&note.kind).map_err(AppError::Usage)?;
    let is_big = matches!(kind, ValueKind::Number(_, Endian::Big) | ValueKind::Text(TextKind::Utf16Big));
    let bytes = ("u8", "uchar", None, Some(note.length));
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
        ValueKind::Text(TextKind::Utf8 | TextKind::Latin) => ("char", "char", Some("ascii"), Some(note.length)),
        ValueKind::Text(TextKind::Utf16 | TextKind::Utf16Big) => ("char16", "wchar_t", Some("utf16le"), note.length.checked_div(2)),
        ValueKind::Bytes => bytes,
    };
    return Ok(Names { pattern, binary, layout, row, is_big });
}

fn line_of(note: &ByteNote, format: &str, taken: &mut BTreeSet<String>) -> Result<String, AppError>
{
    let Names { pattern, binary, layout, row, is_big } = names_of(note)?;
    let row = row.map(|count| return format!("[{count}]")).unwrap_or_default();
    let (shown, words) = (quoted(&note.name), quoted(&note.words));
    return Ok(match format
    {
        "hexpat" => {
            let order = if is_big { "be " } else { "" };
            format!("{order}{pattern} {}{row} @ 0x{:X} [[name({shown}), comment({words})]];\n", identifier(&note.name, taken), note.at)
        }
        "bt" => {
            let (before, after) = if is_big { ("BigEndian(); ", " LittleEndian();") } else { ("", "") };
            format!("{before}FSeek(0x{:X}); {binary} {}{row} <name={shown}, comment={words}>;{after}\n", note.at, identifier(&note.name, taken))
        }
        _ => {
            // A layout has one order of bytes for the whole save, so what stands in the other one goes in as bytes.
            let kind = layout.filter(|_| return !is_big);
            let length = if row.is_empty() && kind.is_some() { String::new() } else { format!("length = {}\n", note.length) };
            let read_as = if kind.is_none() && note.kind != "hex" { format!("# Read here as {}.\n", note.kind) } else { String::new() };
            format!(
                "{read_as}[[format.field]]\npath = {shown}\nat = 0x{:X}\ntype = \"{}\"\n{length}description = {words}\nconfidence = \"inferred\"\n\n",
                note.at,
                kind.unwrap_or("bytes")
            )
        }
    });
}

/// Write notes as a template, `hexpat` or `bt`, or as the fields of a `save-layout.toml`, `layout`.
pub fn exported_notes(notes: &[ByteNote], format: &str) -> Result<String, AppError>
{
    let mut text = match format
    {
        "hexpat" => "// Notes about a file, written by SA Mod Manager.\n#pragma endian little\n\n",
        "bt" => "// Notes about a file, written by SA Mod Manager.\nLittleEndian();\n\n",
        "layout" => "# Notes about a save, for the [[format]] of a save-layout.toml. A field can be edited once its confidence\n# is \"verified\" and it has the limits of an `edit`.\n\n",
        other => return Err(AppError::Usage(format!("notes are written as hexpat, bt or layout, not as {other}"))),
    }
    .to_string();
    let mut taken = BTreeSet::new();
    for note in notes
    {
        write!(text, "{}", line_of(note, format, &mut taken)?).map_err(|err| return AppError::Tool(format!("write the notes: {err}")))?;
    }
    return Ok(text);
}
