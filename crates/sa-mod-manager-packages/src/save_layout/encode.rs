//! Encoding one edited field value back into its stored bytes, within the
//! bounds the layout gives it.

use super::annotated::{AnnotatedField, BitRange, EditBounds, Endian, FieldType};
use super::typed_number::plain_number;
use crate::prelude::AppError;

/// The bytes of a field with a new value. `stored` is what they are now: a
/// field of some bits leaves the others as they are.
pub fn encode_field_value(
    field: &AnnotatedField,
    edit: &EditBounds,
    endian: Endian,
    input: &str,
    stored: &[u8],
) -> Result<Vec<u8>, AppError>
{
    if let Some(bits) = field.bits
    {
        return encode_bits(field, bits, edit, endian, input, stored);
    }
    if field.kind == FieldType::Bits || field.kind == FieldType::Bytes
    {
        return Err(AppError::Usage(format!(
            "editing a `{}` field is not supported by the save patch command",
            field.kind.name()
        )));
    }
    if matches!(field.kind, FieldType::Ascii | FieldType::Utf16le)
    {
        return encode_text_field(field, input);
    }
    if field.kind == FieldType::Bool8
    {
        let value = match input.trim()
        {
            "true" | "1" => 1u8,
            "false" | "0" => 0u8,
            other =>
            {
                return Err(AppError::Usage(format!(
                    "field `{}` needs true, false, 1 or 0; got `{other}`",
                    field.path
                )));
            }
        };
        return Ok(vec![value]);
    }
    if field.kind == FieldType::F32
    {
        return encode_float_field(field, edit, endian, input);
    }
    let raw = parse_stored_integer(field, input)?;
    check_bounds(field, edit, raw.to_string().parse::<f64>().unwrap_or_default(), input)?;
    return encode_integer_field(field, endian, raw);
}

fn parse_stored_integer(field: &AnnotatedField, input: &str) -> Result<i64, AppError>
{
    if let Some(scale) = field.scale
    {
        let parsed = plain_number(input).parse::<f64>().map_err(|_| {
            AppError::Usage(format!("field `{}` needs a number, and not `{}`", field.path, input.trim()))
        })?;
        if !parsed.is_finite()
        {
            return Err(AppError::Usage(format!("field `{}` needs a finite number", field.path)));
        }
        if scale.to_bits() == 0
        {
            return Err(AppError::Tool(format!("field `{}` has a zero scale", field.path)));
        }
        let raw = (parsed / scale).round();
        return float_to_integer(field, raw);
    }
    return plain_number(input).parse::<i64>().map_err(|err| {
        AppError::Usage(format!("field `{}` needs an integer: {err}", field.path))
    });
}

fn float_to_integer(field: &AnnotatedField, value: f64) -> Result<i64, AppError>
{
    if !value.is_finite()
    {
        return Err(AppError::Usage(format!("field `{}` value is not finite", field.path)));
    }
    let text = format!("{value:.0}");
    return text.parse::<i64>().map_err(|_| {
        AppError::Usage(format!(
            "field `{}` value does not fit a 64-bit integer",
            field.path
        ))
    });
}

fn encode_bits(
    field: &AnnotatedField,
    bits: BitRange,
    edit: &EditBounds,
    endian: Endian,
    input: &str,
    stored: &[u8],
) -> Result<Vec<u8>, AppError>
{
    let refuse = |reason: String| return AppError::Usage(format!("field `{}` {reason}", field.path));
    let value: u64 = match plain_number(input).as_ref()
    {
        "true" if bits.count == 1 => 1,
        "false" if bits.count == 1 => 0,
        text => text.parse().map_err(|_| return refuse(format!("needs a whole number; got `{text}`")))?,
    };
    check_bounds(field, edit, value.to_string().parse::<f64>().unwrap_or_default(), input)?;
    let mut buffer = [0u8; 8];
    let (Some(mask), Some(low)) = (bits.mask(), buffer.get_mut(..stored.len())) else
    {
        return Err(refuse("is too long to edit".to_string()));
    };
    low.copy_from_slice(stored);
    if endian == Endian::Big
    {
        low.reverse();
    }
    let moved = value
        .checked_shl(bits.from)
        .filter(|moved| return moved & !mask == 0 && moved.checked_shr(bits.from) == Some(value))
        .ok_or_else(|| return refuse(format!("has {} bit(s), too few for {value}", bits.count)))?;
    let merged = (u64::from_le_bytes(buffer) & !mask) | moved;
    let mut encoded: Vec<u8> = merged.to_le_bytes().into_iter().take(stored.len()).collect();
    if endian == Endian::Big
    {
        encoded.reverse();
    }
    return Ok(encoded);
}

/// Refuse a stored number outside the field's bounds. The message has it, and
/// the bound, the way they are typed.
fn check_bounds(field: &AnnotatedField, edit: &EditBounds, value: f64, input: &str) -> Result<(), AppError>
{
    if let Some(min) = &edit.min
    {
        let bound = min.as_f64().unwrap_or_default();
        if value.total_cmp(&bound) == std::cmp::Ordering::Less
        {
            return Err(AppError::Usage(format!(
                "field `{}` takes at least {}, and {} is less",
                field.path,
                field.shown_bound(min),
                input.trim()
            )));
        }
    }
    if let Some(max) = &edit.max
    {
        let bound = max.as_f64().unwrap_or_default();
        if value.total_cmp(&bound) == std::cmp::Ordering::Greater
        {
            return Err(AppError::Usage(format!(
                "field `{}` takes at most {}, and {} is more",
                field.path,
                field.shown_bound(max),
                input.trim()
            )));
        }
    }
    if !edit.is_listed(value)
    {
        let taken: Vec<String> = edit.one_of.iter().map(i64::to_string).collect();
        return Err(AppError::Usage(format!("field `{}` takes one of {}, and not {}", field.path, taken.join(", "), input.trim())));
    }
    return Ok(());
}

fn encode_float_field(
    field: &AnnotatedField,
    edit: &EditBounds,
    endian: Endian,
    input: &str,
) -> Result<Vec<u8>, AppError>
{
    let parsed = plain_number(input).parse::<f64>().map_err(|_| {
        AppError::Usage(format!("field `{}` needs a number, and not `{}`", field.path, input.trim()))
    })?;
    if !parsed.is_finite()
    {
        return Err(AppError::Usage(format!("field `{}` needs a finite number", field.path)));
    }
    let scale = field.scale.unwrap_or(1.0);
    if scale.to_bits() == 0
    {
        return Err(AppError::Tool(format!("field `{}` has a zero scale", field.path)));
    }
    let raw = parsed / scale;
    check_bounds(field, edit, raw, input)?;
    let raw_f32 = raw.to_string().parse::<f32>().map_err(|err| {
        AppError::Usage(format!("field `{}` value does not fit f32: {err}", field.path))
    })?;
    let bytes = match endian
    {
        Endian::Little => raw_f32.to_le_bytes(),
        Endian::Big => raw_f32.to_be_bytes(),
    };
    return Ok(bytes.to_vec());
}

fn encode_text_field(field: &AnnotatedField, input: &str) -> Result<Vec<u8>, AppError>
{
    let mut out = vec![0u8; field.length];
    if field.kind == FieldType::Ascii
    {
        let source = input.as_bytes();
        if source.len() > field.length
        {
            return Err(AppError::Usage(format!(
                "field `{}` holds at most {} bytes",
                field.path, field.length
            )));
        }
        if let Some(slot) = out.get_mut(..source.len())
        {
            slot.copy_from_slice(source);
        }
        return Ok(out);
    }
    let units: Vec<u16> = input.encode_utf16().collect();
    let needed = units.len().saturating_mul(2);
    if needed > field.length || field.length & 1 != 0
    {
        return Err(AppError::Usage(format!(
            "field `{}` holds at most {} UTF-16 units",
            field.path,
            field.length / 2
        )));
    }
    for (index, unit) in units.iter().enumerate()
    {
        let offset = index.saturating_mul(2);
        if let Some(slot) = out.get_mut(offset..offset.saturating_add(2))
        {
            slot.copy_from_slice(&unit.to_le_bytes());
        }
    }
    return Ok(out);
}

fn encode_integer_field(
    field: &AnnotatedField,
    endian: Endian,
    raw: i64,
) -> Result<Vec<u8>, AppError>
{
    let range_error = || {
        AppError::Usage(format!(
            "value {raw} does not fit field `{}` type {}",
            field.path,
            field.kind.name()
        ))
    };
    let bytes = match field.kind
    {
        FieldType::U8 =>
        {
            let value = u8::try_from(raw).map_err(|_| range_error())?;
            vec![value]
        }
        FieldType::U16 =>
        {
            let value = u16::try_from(raw).map_err(|_| range_error())?;
            match endian
            {
                Endian::Little => value.to_le_bytes().to_vec(),
                Endian::Big => value.to_be_bytes().to_vec(),
            }
        }
        FieldType::U32 =>
        {
            let value = u32::try_from(raw).map_err(|_| range_error())?;
            match endian
            {
                Endian::Little => value.to_le_bytes().to_vec(),
                Endian::Big => value.to_be_bytes().to_vec(),
            }
        }
        FieldType::I8 =>
        {
            let value = i8::try_from(raw).map_err(|_| range_error())?;
            value.to_ne_bytes().to_vec()
        }
        FieldType::I16 =>
        {
            let value = i16::try_from(raw).map_err(|_| range_error())?;
            match endian
            {
                Endian::Little => value.to_le_bytes().to_vec(),
                Endian::Big => value.to_be_bytes().to_vec(),
            }
        }
        FieldType::I32 =>
        {
            let value = i32::try_from(raw).map_err(|_| range_error())?;
            match endian
            {
                Endian::Little => value.to_le_bytes().to_vec(),
                Endian::Big => value.to_be_bytes().to_vec(),
            }
        }
        _ => return Err(range_error()),
    };
    if bytes.len() != field.length
    {
        return Err(AppError::Tool(format!(
            "field `{}` byte length {} does not match its type width {}",
            field.path,
            field.length,
            bytes.len()
        )));
    }
    return Ok(bytes);
}

#[cfg(test)]
mod tests
{
    use super::encode_field_value;
    use crate::save_layout::annotated::{
        AnnotatedField, BitRange, Confidence, EditBounds, Endian, FieldType,
    };

    fn bits_field(from: u32, count: u32, length: usize) -> AnnotatedField
    {
        return AnnotatedField {
            path: "record.flag".to_string(),
            offset: 0,
            length,
            kind: FieldType::Bits,
            raw_bytes: vec![0; length],
            value: serde_json::json!(0),
            scale: None,
            unit: String::new(),
            category: String::new(),
            description: String::new(),
            confidence: Confidence::Verified,
            source: String::new(),
            edit: None,
            closed_by: None,
            in_file_name: false,
            bits: Some(BitRange { from, count }),
        };
    }

    fn bounds(max: u64) -> EditBounds
    {
        return EditBounds { min: Some(0.into()), max: Some(max.into()), one_of: Vec::new() };
    }

    #[test]
    fn an_edited_bit_leaves_the_others_as_they_are()
    {
        let field = bits_field(1, 1, 1);
        let set = encode_field_value(&field, &bounds(1), Endian::Little, "1", &[0b1010_0001]);
        assert_eq!(set.expect("set the bit"), [0b1010_0011]);
        let cleared = encode_field_value(&field, &bounds(1), Endian::Little, "false", &[0xFF]);
        assert_eq!(cleared.expect("clear the bit"), [0b1111_1101]);
    }

    #[test]
    fn edited_bits_of_a_longer_number_follow_the_byte_order()
    {
        let field = bits_field(6, 4, 2);
        let little = encode_field_value(&field, &bounds(15), Endian::Little, "9", &[0xFF, 0xFF]);
        assert_eq!(little.expect("little-endian"), [0x7F, 0xFE]);
        let big = encode_field_value(&field, &bounds(15), Endian::Big, "9", &[0xFF, 0xFF]);
        assert_eq!(big.expect("big-endian"), [0xFE, 0x7F]);
        let all = bits_field(0, 64, 8);
        let whole = encode_field_value(&all, &bounds(u64::MAX), Endian::Little, "258", &[0xFF; 8]);
        assert_eq!(whole.expect("all 64 bits"), [2, 1, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_value_that_does_not_fit_its_bits_is_refused()
    {
        let open = EditBounds { min: Some(0.into()), max: None, one_of: Vec::new() };
        let field = bits_field(1, 2, 1);
        for (edit, input, reason) in [
            (&open, "4", "too few"),
            (&bounds(2), "3", "takes at most 2, and 3 is more"),
            (&open, "-1", "whole number"),
            (&open, "true", "whole number"),
        ]
        {
            let error = encode_field_value(&field, edit, Endian::Little, input, &[0]).expect_err(input);
            assert!(error.to_string().contains(reason), "{input}: {error}");
        }
    }
}
