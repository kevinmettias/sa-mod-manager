//! The names a package has for the places of a save, written in the template language of a hex editor.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Endian, FieldType};
use crate::prelude::{AppError, BTreeSet};
use sa_mod_manager_byte_editing::source::ByteSource;
use std::fmt::Write;
use super::counted_places::CountedPlaces;

/// `player.money` as a name of a program, and one that is not taken yet.
pub(super) fn identifier(path: &str, taken: &mut BTreeSet<String>) -> String
{
    let mut name: String = path.chars().map(|letter| return if letter.is_ascii_alphanumeric() { letter } else { '_' }).collect();
    if !name.starts_with(|first: char| return first.is_ascii_alphabetic())
    {
        name.insert(0, '_');
    }
    let numbered = |number: u32| return if number == 0 { format!("f_{name}") } else { format!("f_{name}_{number}") };
    let free = (0u32..).map(numbered).find(|name| return !taken.contains(name)).unwrap_or_default();
    taken.insert(free.clone());
    return free;
}

/// `text` between quotes, on one line.
pub(super) fn quoted(text: &str) -> String
{
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    return format!("\"{}\"", line.replace('\\', "\\\\").replace('"', "'"));
}

/// How a language writes a type, and how many of it a field has when it is a row.
struct Written
{
    type_name: &'static str,
    count: Option<usize>,
}

/// The names of the types in the order `u8 u16 u32 i8 i16 i32 f32 bool char wide`.
fn written(field: &AnnotatedField, names: [&'static str; 10]) -> Written
{
    let [u8_, u16_, u32_, i8_, i16_, i32_, f32_, bool_, char_, wide] = names;
    let one = |type_name: &'static str| return Written { type_name, count: None };
    return match field.kind
    {
        FieldType::U8 => one(u8_),
        FieldType::U16 => one(u16_),
        FieldType::U32 => one(u32_),
        FieldType::I8 => one(i8_),
        FieldType::I16 => one(i16_),
        FieldType::I32 => one(i32_),
        FieldType::F32 => one(f32_),
        FieldType::Bool8 => one(bool_),
        FieldType::Ascii => Written { type_name: char_, count: Some(field.length) },
        FieldType::Utf16le => Written { type_name: wide, count: Some(field.length.checked_div(2).unwrap_or_default()) },
        FieldType::Bits | FieldType::Bytes => match field.length
        {
            1 => one(u8_),
            2 => one(u16_),
            4 => one(u32_),
            _ => Written { type_name: u8_, count: Some(field.length) },
        },
    };
}

fn note_of(field: &AnnotatedField) -> String
{
    let bits = field.bits.map(|bits| return format!("bits {} to {}", bits.from, bits.from.saturating_add(bits.count).saturating_sub(1)));
    let parts = [Some(field.description.clone()), bits, Some(field.unit.clone())];
    return parts.into_iter().flatten().filter(|part| return !part.is_empty()).collect::<Vec<_>>().join("; ");
}

/// Write the fields of a save as a template: `hexpat` for pattern files, `bt` for binary templates. In a save that has
/// marks the places are counted from those, so that it reads the next save as well.
pub fn exported_template(fields: &AnnotatedLayout, format: &str, source: &dyn ByteSource) -> Result<String, AppError>
{
    let is_pattern = match format
    {
        "hexpat" => true,
        "bt" => false,
        other => return Err(AppError::Usage(format!("templates are written as hexpat or bt, not as {other}"))),
    };
    let is_little = matches!(fields.endian, Endian::Little);
    let mut head = format!("// The fields of {}, written by SA Mod Manager from its package data.\n", fields.format);
    head.push_str(match (is_pattern, is_little)
    {
        (true, true) => "#pragma endian little\n\n",
        (true, false) => "#pragma endian big\n\n",
        (false, true) => "LittleEndian();\n\n",
        (false, false) => "BigEndian();\n\n",
    });
    let names = if is_pattern
    {
        ["u8", "u16", "u32", "s8", "s16", "s32", "float", "bool", "char", "char16"]
    }
    else
    {
        ["uchar", "ushort", "uint", "char", "short", "int", "float", "uchar", "char", "wchar_t"]
    };
    let (mut text, mut places) = (String::new(), CountedPlaces::of(source));
    let mut taken = BTreeSet::new();
    for field in fields.fields.iter().filter(|field| return !field.in_file_name && field.length > 0)
    {
        let name = identifier(&field.path, &mut taken);
        let Written { type_name, count } = written(field, names);
        let row = count.map(|count| return format!("[{count}]")).unwrap_or_default();
        let shown = quoted(&field.path);
        // A save has tens of thousands of fields, and most of them need no words.
        let note = Some(note_of(field)).filter(|note| return !note.is_empty()).map(|note| return quoted(&note));
        let note = note.map(|note| return if is_pattern { format!(", comment({note})") } else { format!(", comment={note}") }).unwrap_or_default();
        let at = places.in_template(u64::try_from(field.offset).unwrap_or(u64::MAX));
        let line = if is_pattern
        {
            format!("{type_name} {name}{row} @ {at} [[name({shown}){note}]];")
        }
        else
        {
            format!("FSeek({at}); {type_name} {name}{row} <name={shown}{note}>;")
        };
        writeln!(text, "{line}").map_err(|err| return AppError::Tool(format!("write the template: {err}")))?;
    }
    return Ok(format!("{head}{}{text}", places.head(format)));
}
