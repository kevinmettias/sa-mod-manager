//! The lists of a save whose places a package has names for.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Endian as ByteOrder, FieldType};
use sa_mod_manager_byte_editing::records::{KnownList, NamedPlace, known_lists};
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, TextKind, ValueKind};

/// The lists that the package names, such as its garages, vehicles and zones, in the order in which they stand.
#[must_use]
pub fn named_lists(layout: &AnnotatedLayout) -> Vec<KnownList>
{
    let endian = if matches!(layout.endian, ByteOrder::Big) { Endian::Big } else { Endian::Little };
    let in_file = layout.fields.iter().filter(|field| return !field.in_file_name && field.length > 0);
    let places: Vec<NamedPlace> = in_file.map(|field| {
        return NamedPlace { name: field.path.clone(), at: u64::try_from(field.offset).unwrap_or(u64::MAX), length: field.length, kind: kind_of(field, endian) };
    }).collect();
    return known_lists(&places);
}

fn kind_of(field: &AnnotatedField, endian: Endian) -> ValueKind
{
    let number = |kind: NumberKind| return ValueKind::Number(kind, endian);
    return match (field.kind, field.length)
    {
        (FieldType::U8 | FieldType::Bool8, _) | (FieldType::Bits, 1) => number(NumberKind::U8),
        (FieldType::U16, _) | (FieldType::Bits, 2) => number(NumberKind::U16),
        (FieldType::U32, _) | (FieldType::Bits, 4) => number(NumberKind::U32),
        (FieldType::I8, _) => number(NumberKind::I8),
        (FieldType::I16, _) => number(NumberKind::I16),
        (FieldType::I32, _) => number(NumberKind::I32),
        (FieldType::F32, _) => number(NumberKind::F32),
        (FieldType::Ascii, _) => ValueKind::Text(TextKind::Latin),
        (FieldType::Utf16le, _) => ValueKind::Text(TextKind::Utf16),
        (FieldType::Bits | FieldType::Bytes, _) => ValueKind::Bytes,
    };
}
