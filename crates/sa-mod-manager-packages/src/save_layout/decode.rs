//! Decoding one field value from its raw bytes in a resolved save buffer.

use std::fmt::Write as _;
use crate::prelude::*;
use super::annotated::{AnnotatedField, BitRange, Confidence, EditBounds, Endian, FieldType};
use super::context::{LayoutContext, format_error};
use super::schema::{EditSchema, ElementSchema, FieldSchema, Number};

/// The attributes shared by top-level fields, scalar array elements and
/// struct element fields.
#[derive(Clone)]
pub(super) struct ValueAttributes
{
    kind: FieldType,
    scale: Option<f64>,
    unit: String,
    category: String,
    description: String,
    confidence: Confidence,
    source: String,
    edit: Option<EditBounds>,
    closed_by: Option<String>,
    in_file_name: bool,
    length: Option<usize>,
    bit_offset: u8,
    bit_count: Option<u8>,
}

fn convert_edit(edit: Option<&EditSchema>) -> Option<EditBounds>
{
    let edit = edit?;
    return Some(EditBounds {
        min: edit.min.as_ref().map(|number| number.0.clone()),
        max: edit.max.as_ref().map(|number| number.0.clone()),
        one_of: edit.one_of.clone(),
    });
}

pub(super) fn attributes_from_field(field: &FieldSchema) -> ValueAttributes
{
    return ValueAttributes {
        kind: field.kind,
        scale: field.scale.as_ref().map(Number::as_f64),
        unit: field.unit.clone().unwrap_or_default(),
        category: field.category.clone().unwrap_or_default(),
        description: field.description.clone().unwrap_or_default(),
        confidence: field.confidence.unwrap_or_default(),
        source: field.source.clone().unwrap_or_default(),
        edit: convert_edit(field.edit.as_ref()),
        closed_by: None,
        in_file_name: field.in_file_name,
        length: field.length,
        bit_offset: field.bit_offset.unwrap_or(0),
        bit_count: field.bit_count,
    };
}

pub(super) fn attributes_from_element(element: &ElementSchema, kind: FieldType) -> ValueAttributes
{
    return ValueAttributes {
        kind,
        scale: element.scale.as_ref().map(Number::as_f64),
        unit: element.unit.clone().unwrap_or_default(),
        category: element.category.clone().unwrap_or_default(),
        description: element.description.clone().unwrap_or_default(),
        confidence: element.confidence.unwrap_or_default(),
        source: element.source.clone().unwrap_or_default(),
        edit: convert_edit(element.edit.as_ref()),
        closed_by: None,
        in_file_name: element.in_file_name,
        length: element.length,
        bit_offset: element.bit_offset.unwrap_or(0),
        bit_count: element.bit_count,
    };
}

impl ValueAttributes
{
    /// The same value in `bit_count` bits of its byte, the lowest of them at `bit_offset`.
    pub(super) fn at_bits(&self, bit_offset: u8, bit_count: u8) -> Self
    {
        return Self { bit_offset, bit_count: Some(bit_count), ..self.clone() };
    }

    /// Take the edit away in a save where `field` does not hold what it asks for.
    pub(super) fn close_edit(&mut self, field: &str)
    {
        self.edit = None;
        self.closed_by = Some(field.to_string());
    }
}

pub(super) struct DecodedScalar
{
    pub(super) field: AnnotatedField,
    pub(super) integer: Option<i64>,
}

fn scalar_length(
    layout: &LayoutContext<'_>,
    path: &str,
    offset: usize,
    attributes: &ValueAttributes,
) -> Result<usize, AppError>
{
    if let Some(width) = attributes.kind.fixed_width()
    {
        return Ok(width);
    }
    match attributes.kind
    {
        FieldType::Bits => return Ok(attributes.length.unwrap_or(1)),
        FieldType::Bytes =>
        {
            let Some(length) = attributes.length else
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!("field `{path}`: `bytes` needs `length`"),
                ));
            };
            return Ok(length);
        }
        FieldType::Ascii =>
        {
            if let Some(length) = attributes.length
            {
                return Ok(length);
            }
            return scan_ascii_length(layout, path, offset);
        }
        FieldType::Utf16le =>
        {
            if let Some(length) = attributes.length
            {
                return Ok(length);
            }
            return scan_utf16_length(layout, path, offset);
        }
        _ => return Ok(0),
    }
}

fn scan_ascii_length(layout: &LayoutContext<'_>, path: &str, offset: usize) -> Result<usize, AppError>
{
    if offset > layout.logical_len
    {
        return Err(out_of_bounds(layout, path, offset, 1));
    }
    let mut cursor = offset;
    while cursor < layout.logical_len
    {
        if layout.padded_byte(cursor) == 0
        {
            break;
        }
        cursor = cursor
            .checked_add(1)
            .ok_or_else(|| format_error(&layout.format.id, &format!("field `{path}`: offset overflows")))?;
    }
    return cursor
        .checked_sub(offset)
        .ok_or_else(|| format_error(&layout.format.id, &format!("field `{path}`: length underflows")));
}

fn scan_utf16_length(layout: &LayoutContext<'_>, path: &str, offset: usize) -> Result<usize, AppError>
{
    if offset > layout.logical_len || layout.logical_len.saturating_sub(offset) < 2
    {
        return Ok(0);
    }
    let mut cursor = offset;
    while cursor
        .checked_add(2)
        .is_some_and(|end| end <= layout.logical_len)
    {
        let low = layout.padded_byte(cursor);
        let high = layout.padded_byte(cursor.saturating_add(1));
        if low == 0 && high == 0
        {
            break;
        }
        cursor = cursor
            .checked_add(2)
            .ok_or_else(|| format_error(&layout.format.id, &format!("field `{path}`: offset overflows")))?;
    }
    return cursor
        .checked_sub(offset)
        .ok_or_else(|| format_error(&layout.format.id, &format!("field `{path}`: length underflows")));
}

fn out_of_bounds(layout: &LayoutContext<'_>, path: &str, offset: usize, length: usize) -> AppError
{
    return format_error(
        &layout.format.id,
        &format!(
            "field `{path}` at {offset:#x} with length {length} lies past the {:#x}-byte save, so it was cut off or is damaged",
            layout.logical_len
        ),
    );
}

pub(super) fn decode_scalar(
    layout: &LayoutContext<'_>,
    path: &str,
    offset: usize,
    attributes: &ValueAttributes,
) -> Result<DecodedScalar, AppError>
{
    let length = scalar_length(layout, path, offset, attributes)?;
    let end = offset
        .checked_add(length)
        .ok_or_else(|| format_error(&layout.format.id, &format!("field `{path}`: byte range overflows")))?;
    if end > layout.logical_len
    {
        return Err(out_of_bounds(layout, path, offset, length));
    }
    let mut raw_bytes = Vec::with_capacity(length);
    for step in 0..length
    {
        raw_bytes.push(layout.padded_byte(offset.saturating_add(step)));
    }
    let (value, integer) = decode_value(layout, path, &raw_bytes, attributes)?;
    let field = AnnotatedField {
        path: path.to_string(),
        offset,
        length,
        kind: attributes.kind,
        raw_bytes,
        value,
        scale: attributes.scale,
        unit: attributes.unit.clone(),
        category: attributes.category.clone(),
        description: attributes.description.clone(),
        confidence: attributes.confidence,
        source: attributes.source.clone(),
        edit: attributes.edit.clone(),
        closed_by: attributes.closed_by.clone(),
        in_file_name: attributes.in_file_name,
        bits: bit_range(attributes, length),
    };
    return Ok(DecodedScalar { field, integer });
}

fn decode_value(
    layout: &LayoutContext<'_>,
    path: &str,
    raw: &[u8],
    attributes: &ValueAttributes,
) -> Result<(serde_json::Value, Option<i64>), AppError>
{
    let scale = attributes.scale;
    let endian = layout.format.endian;
    return match attributes.kind
    {
        FieldType::U8 =>
        {
            let value = read_u8(raw);
            Ok((unsigned_json(u64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::U16 =>
        {
            let value = read_u16(raw, endian);
            Ok((unsigned_json(u64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::U32 =>
        {
            let value = read_u32(raw, endian);
            Ok((unsigned_json(u64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::I8 =>
        {
            let value = read_i8(raw);
            Ok((signed_json(i64::from(value), f64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::I16 =>
        {
            let value = read_i16(raw, endian);
            Ok((signed_json(i64::from(value), f64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::I32 =>
        {
            let value = read_i32(raw, endian);
            Ok((signed_json(i64::from(value), f64::from(value), scale), Some(i64::from(value))))
        }
        FieldType::F32 =>
        {
            let bits = read_u32(raw, endian);
            let value = f32::from_bits(bits);
            let number = f64::from(value);
            Ok((float_json(number, scale), None))
        }
        FieldType::Bool8 =>
        {
            let value = read_u8(raw) != 0;
            Ok((serde_json::json!(value), None))
        }
        FieldType::Bits =>
        {
            let extracted = decode_bits(layout, path, raw, attributes)?;
            let integer = i64::try_from(extracted).ok();
            Ok((unsigned_json(extracted, scale), integer))
        }
        FieldType::Ascii =>
        {
            let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
            let text = String::from_utf8_lossy(raw.get(..end).unwrap_or(raw)).into_owned();
            Ok((serde_json::json!(text), None))
        }
        FieldType::Utf16le =>
        {
            if raw.len() & 1 != 0
            {
                return Err(format_error(
                    &layout.format.id,
                    &format!("field `{path}`: utf16le data has an odd byte length"),
                ));
            }
            let units: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .take_while(|unit| *unit != 0)
                .collect();
            return Ok((serde_json::json!(String::from_utf16_lossy(&units)), None));
        }
        FieldType::Bytes =>
        {
            let mut hex = String::with_capacity(raw.len().saturating_mul(2));
            for byte in raw
            {
                let _ = write!(&mut hex, "{byte:02x}");
            }
            return Ok((serde_json::json!(hex), None));
        }
    };
}

/// A field as it is declared, holding zeros, with no place in a save.
pub(super) fn blank_field(path: &str, attributes: &ValueAttributes) -> AnnotatedField
{
    let default_length = if attributes.kind == FieldType::Bits { 1 } else { 0 };
    let length = attributes.kind.fixed_width().or(attributes.length).unwrap_or(default_length);
    return AnnotatedField {
        path: path.to_string(),
        offset: 0,
        length,
        kind: attributes.kind,
        raw_bytes: vec![0; length],
        value: serde_json::json!(0),
        scale: attributes.scale,
        unit: attributes.unit.clone(),
        category: attributes.category.clone(),
        description: attributes.description.clone(),
        confidence: attributes.confidence,
        source: attributes.source.clone(),
        edit: attributes.edit.clone(),
        closed_by: attributes.closed_by.clone(),
        in_file_name: attributes.in_file_name,
        bits: bit_range(attributes, length),
    };
}

/// The bits a `bits` field of `length` bytes is; nothing for any other type.
fn bit_range(attributes: &ValueAttributes, length: usize) -> Option<BitRange>
{
    if attributes.kind != FieldType::Bits
    {
        return None;
    }
    let from = u32::from(attributes.bit_offset);
    let count = match attributes.bit_count
    {
        Some(count) => u32::from(count),
        None => u32::try_from(length).ok()?.checked_mul(u8::BITS)?.checked_sub(from)?,
    };
    return Some(BitRange { from, count });
}

fn decode_bits(
    layout: &LayoutContext<'_>,
    path: &str,
    raw: &[u8],
    attributes: &ValueAttributes,
) -> Result<u64, AppError>
{
    let endian = layout.format.endian;
    let total_bits = raw.len().saturating_mul(8);
    let offset = usize::from(attributes.bit_offset);
    let count = attributes
        .bit_count
        .map_or_else(|| total_bits.saturating_sub(offset), usize::from);
    if offset >= total_bits || count == 0 || offset.checked_add(count).is_none_or(|end| end > total_bits)
    {
        return Err(format_error(
            &layout.format.id,
            &format!("field `{path}`: bit range {offset}+{count} is outside {total_bits} bits"),
        ));
    }
    let raw_bits = read_bits_raw(raw, endian);
    let shift = u32::try_from(offset).unwrap_or(0);
    let shifted = raw_bits.checked_shr(shift).unwrap_or(0);
    let mask = if count >= 64
    {
        u64::MAX
    }
    else
    {
        1u64
            .checked_shl(u32::try_from(count).unwrap_or(64))
            .unwrap_or(0)
            .wrapping_sub(1)
    };
    return Ok(shifted & mask);
}

fn read_bits_raw(raw: &[u8], endian: Endian) -> u64
{
    let mut value = 0u64;
    let last = raw.len().saturating_sub(1);
    for (position, byte) in raw.iter().enumerate()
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
        let shifted = u64::from(*byte).checked_shl(shift).unwrap_or(0);
        value |= shifted;
    }
    return value;
}

/// Have a field of a save that was read hold another number, given as the bits that would
/// stand in the save. Says whether that is another value. A text stays as it is.
pub(crate) fn put_number(field: &mut AnnotatedField, number: u32, endian: Endian) -> bool
{
    let raw = match (field.kind, field.bits.and_then(|bits| return Some((bits, bits.mask()?))))
    {
        (FieldType::Bits, Some((bits, mask))) =>
        {
            let others = read_bits_raw(&field.raw_bytes, endian) & !mask;
            others | (u64::from(number).checked_shl(bits.from).unwrap_or_default() & mask)
        }
        (FieldType::Bits | FieldType::Bytes | FieldType::Ascii | FieldType::Utf16le, _) => return false,
        _ => u64::from(number),
    };
    let mut bytes: Vec<u8> = raw.to_le_bytes().into_iter().take(field.raw_bytes.len()).collect();
    if endian == Endian::Big
    {
        bytes.reverse();
    }
    let value = match field.kind
    {
        FieldType::I8 => signed_json(i64::from(read_i8(&bytes)), f64::from(read_i8(&bytes)), field.scale),
        FieldType::I16 => signed_json(i64::from(read_i16(&bytes, endian)), f64::from(read_i16(&bytes, endian)), field.scale),
        FieldType::I32 => signed_json(i64::from(read_i32(&bytes, endian)), f64::from(read_i32(&bytes, endian)), field.scale),
        FieldType::F32 => float_json(f64::from(f32::from_bits(number)), field.scale),
        FieldType::Bool8 => serde_json::json!(number != 0),
        FieldType::Bits =>
        {
            let from = field.bits.map_or(0, |bits| return bits.from);
            let mask = field.bits.and_then(super::annotated::BitRange::mask).unwrap_or_default();
            unsigned_json((raw & mask).checked_shr(from).unwrap_or_default(), field.scale)
        }
        _ => unsigned_json(read_bits_raw(&bytes, endian), field.scale),
    };
    let is_another = value != field.value;
    (field.raw_bytes, field.value) = (bytes, value);
    return is_another;
}

fn unsigned_json(value: u64, scale: Option<f64>) -> serde_json::Value
{
    return match scale
    {
        Some(factor) =>
        {
            let rendered = value.to_string().parse::<f64>().unwrap_or_default();
            float_number(rendered * factor)
        }
        None => serde_json::json!(value),
    };
}

fn float_json(value: f64, scale: Option<f64>) -> serde_json::Value
{
    let factor = scale.unwrap_or(1.0);
    return float_number(value * factor);
}

fn signed_json(integer: i64, as_float: f64, scale: Option<f64>) -> serde_json::Value
{
    return match scale
    {
        Some(factor) => float_number(as_float * factor),
        None => serde_json::json!(integer),
    };
}

fn float_number(value: f64) -> serde_json::Value
{
    return serde_json::Number::from_f64(value).map_or_else(
        || serde_json::Value::String(value.to_string()),
        serde_json::Value::Number,
    );
}

fn read_u8(raw: &[u8]) -> u8
{
    return raw.first().copied().unwrap_or(0);
}

fn read_i8(raw: &[u8]) -> i8
{
    return i8::from_ne_bytes([read_u8(raw)]);
}

fn read_two(raw: &[u8]) -> [u8; 2]
{
    return [raw.first().copied().unwrap_or(0), raw.get(1).copied().unwrap_or(0)];
}

fn read_u16(raw: &[u8], endian: Endian) -> u16
{
    let bytes = read_two(raw);
    return match endian
    {
        Endian::Little => u16::from_le_bytes(bytes),
        Endian::Big => u16::from_be_bytes(bytes),
    };
}

fn read_i16(raw: &[u8], endian: Endian) -> i16
{
    let bytes = read_two(raw);
    return match endian
    {
        Endian::Little => i16::from_le_bytes(bytes),
        Endian::Big => i16::from_be_bytes(bytes),
    };
}

fn read_four(raw: &[u8]) -> [u8; 4]
{
    return [
        raw.first().copied().unwrap_or(0),
        raw.get(1).copied().unwrap_or(0),
        raw.get(2).copied().unwrap_or(0),
        raw.get(3).copied().unwrap_or(0),
    ];
}

fn read_u32(raw: &[u8], endian: Endian) -> u32
{
    let bytes = read_four(raw);
    return match endian
    {
        Endian::Little => u32::from_le_bytes(bytes),
        Endian::Big => u32::from_be_bytes(bytes),
    };
}

fn read_i32(raw: &[u8], endian: Endian) -> i32
{
    let bytes = read_four(raw);
    return match endian
    {
        Endian::Little => i32::from_le_bytes(bytes),
        Endian::Big => i32::from_be_bytes(bytes),
    };
}

