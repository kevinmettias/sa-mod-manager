//! Raw-view search (field path, value in stored form, byte pattern) and the
//! numeric inspector for the byte under the cursor.

use crate::capabilities::save_layout::annotated::{AnnotatedField, AnnotatedLayout, Endian, FieldType};

/// One search hit in the raw view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RawSearchHit
{
    pub kind: &'static str,
    pub offset: usize,
    pub length: usize,
    pub field_path: Option<String>,
}

/// The numeric views of one byte at one endianness.
#[derive(Clone, Debug, Default)]
pub(crate) struct NumericEndian
{
    pub u16: Option<u16>,
    pub i16: Option<i16>,
    pub u32: Option<u32>,
    pub i32: Option<i32>,
    pub f32: Option<f32>,
}

/// What the byte under the cursor looks like at every common width.
#[derive(Clone, Debug, Default)]
pub(crate) struct NumericInspector
{
    pub offset: usize,
    pub u8: Option<u8>,
    pub i8: Option<i8>,
    pub little: NumericEndian,
    pub big: NumericEndian,
}

/// Search field paths, decoded or stored values, and hex byte patterns.
pub(crate) fn search_raw_view(
    bytes: &[u8],
    annotated: &AnnotatedLayout,
    query: &str,
) -> Vec<RawSearchHit>
{
    let trimmed = query.trim();
    if trimmed.is_empty()
    {
        return Vec::new();
    }
    let lowered = trimmed.to_ascii_lowercase();
    let mut hits = Vec::new();
    add_field_hits(annotated, &lowered, &mut hits);
    add_pattern_hits(bytes, annotated, trimmed, &mut hits);
    return hits;
}

fn add_field_hits(annotated: &AnnotatedLayout, lowered: &str, hits: &mut Vec<RawSearchHit>)
{
    for field in &annotated.fields
    {
        if field.path.to_ascii_lowercase().contains(lowered)
        {
            hits.push(RawSearchHit {
                kind: "path",
                offset: field.offset,
                length: field.length,
                field_path: Some(field.path.clone()),
            });
            continue;
        }
        let matched = stored_value_texts(field, annotated.endian)
            .iter()
            .any(|text| text.to_ascii_lowercase().contains(lowered));
        if matched
        {
            hits.push(RawSearchHit {
                kind: "value",
                offset: field.offset,
                length: field.length,
                field_path: Some(field.path.clone()),
            });
        }
    }
}

fn add_pattern_hits(
    bytes: &[u8],
    annotated: &AnnotatedLayout,
    trimmed: &str,
    hits: &mut Vec<RawSearchHit>,
)
{
    let Some(pattern) = parse_hex_pattern(trimmed) else
    {
        return;
    };
    let width = pattern.len();
    if width == 0 || width > bytes.len()
    {
        return;
    }
    for (start, window) in bytes.windows(width).enumerate()
    {
        if window == pattern.as_slice()
        {
            hits.push(RawSearchHit {
                kind: "pattern",
                offset: start,
                length: width,
                field_path: covering_field(annotated, start),
            });
        }
    }
}

fn covering_field(annotated: &AnnotatedLayout, offset: usize) -> Option<String>
{
    return annotated
        .fields
        .iter()
        .find(|field| offset >= field.offset && offset < field.offset.saturating_add(field.length))
        .map(|field| field.path.clone());
}

pub(super) fn stored_value_texts(field: &AnnotatedField, endian: Endian) -> Vec<String>
{
    let mut texts = vec![display_text(&field.value)];
    if let Some(stored) = stored_integer(field, endian)
    {
        texts.push(stored.to_string());
    }
    return texts;
}

fn display_text(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}

fn stored_integer(field: &AnnotatedField, endian: Endian) -> Option<i64>
{
    let bytes = field.raw_bytes.as_slice();
    let read_u16 = || -> Option<u16>
    {
        let array: [u8; 2] = bytes.get(..2)?.try_into().ok()?;
        return Some(match endian
        {
            Endian::Little => u16::from_le_bytes(array),
            Endian::Big => u16::from_be_bytes(array),
        });
    };
    let read_u32 = || -> Option<u32>
    {
        let array: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
        return Some(match endian
        {
            Endian::Little => u32::from_le_bytes(array),
            Endian::Big => u32::from_be_bytes(array),
        });
    };
    return match field.kind
    {
        FieldType::U8 => bytes.first().map(|value| i64::from(*value)),
        FieldType::I8 => bytes.first().map(|value| i64::from(i8::from_ne_bytes([*value]))),
        FieldType::U16 => read_u16().map(i64::from),
        FieldType::I16 => read_u16().map(|value| i64::from(i16::from_ne_bytes(value.to_ne_bytes()))),
        FieldType::U32 => read_u32().map(i64::from),
        FieldType::I32 => read_u32().map(|value| i64::from(i32::from_ne_bytes(value.to_ne_bytes()))),
        FieldType::Bool8 => bytes.first().map(|value| i64::from(*value)),
        FieldType::Bits => read_bits_integer(bytes, endian),
        FieldType::F32 | FieldType::Ascii | FieldType::Utf16le | FieldType::Bytes => None,
    };
}

fn read_bits_integer(bytes: &[u8], endian: Endian) -> Option<i64>
{
    let mut value = 0u64;
    let last = bytes.len().saturating_sub(1);
    for (position, byte) in bytes.iter().enumerate()
    {
        let byte_position = match endian
        {
            Endian::Little => position,
            Endian::Big => last.saturating_sub(position),
        };
        let shift = byte_position
            .checked_mul(8)
            .and_then(|bits| u32::try_from(bits).ok())
            .unwrap_or(0);
        value |= u64::from(*byte).checked_shl(shift).unwrap_or(0);
    }
    return i64::try_from(value).ok();
}

/// Parse compact hex such as `83 09 41` or `830941` into bytes.
pub(crate) fn parse_hex_pattern(query: &str) -> Option<Vec<u8>>
{
    let compact: String = query.chars().filter(|character| !character.is_whitespace()).collect();
    let compact = compact.strip_prefix("0x").unwrap_or(&compact);
    if compact.len() < 2 || compact.len() & 1 != 0 || !compact.chars().all(|character| character.is_ascii_hexdigit())
    {
        return None;
    }
    let (chunks, remainder) = compact.as_bytes().as_chunks::<2>();
    if !remainder.is_empty()
    {
        return None;
    }
    let mut bytes = Vec::new();
    for chunk in chunks
    {
        let text = std::str::from_utf8(chunk).ok()?;
        bytes.push(u8::from_str_radix(text, 16).ok()?);
    }
    return Some(bytes);
}

fn endian_values(bytes: &[u8], offset: usize, endian: Endian) -> NumericEndian
{
    let u16 = array_at::<2>(bytes, offset).map(|array| match endian
    {
        Endian::Little => u16::from_le_bytes(array),
        Endian::Big => u16::from_be_bytes(array),
    });
    let u32 = array_at::<4>(bytes, offset).map(|array| match endian
    {
        Endian::Little => u32::from_le_bytes(array),
        Endian::Big => u32::from_be_bytes(array),
    });
    return NumericEndian {
        u16,
        i16: array_at::<2>(bytes, offset).map(|array| match endian
        {
            Endian::Little => i16::from_le_bytes(array),
            Endian::Big => i16::from_be_bytes(array),
        }),
        u32,
        i32: array_at::<4>(bytes, offset).map(|array| match endian
        {
            Endian::Little => i32::from_le_bytes(array),
            Endian::Big => i32::from_be_bytes(array),
        }),
        f32: u32.map(f32::from_bits),
    };
}

/// Inspect the bytes at one offset at every common numeric width.
pub(crate) fn inspect_numeric(bytes: &[u8], offset: usize) -> NumericInspector
{
    return NumericInspector {
        offset,
        u8: bytes.get(offset).copied(),
        i8: bytes.get(offset).copied().map(|value| i8::from_ne_bytes([value])),
        little: endian_values(bytes, offset, Endian::Little),
        big: endian_values(bytes, offset, Endian::Big),
    };
}

fn array_at<const WIDTH: usize>(bytes: &[u8], offset: usize) -> Option<[u8; WIDTH]>
{
    let end = offset.checked_add(WIDTH)?;
    let slice = bytes.get(offset..end)?;
    return slice.try_into().ok();
}
