//! What a request holds: its fields, and bytes written as hexadecimal.

use crate::failure::refuse;
use serde_json::Value;

/// A text field, empty when it is absent.
pub fn text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

/// The operation the host asks for.
pub fn operation(request: &Value) -> &str
{
    return text(request, "operation");
}

/// Refuse an operation the module does not have.
pub fn refuse_operation(request: &Value) -> !
{
    let operation = operation(request);
    let codec_id = text(request, "codec_id");
    if codec_id.is_empty()
    {
        refuse(format!("this module has no operation `{operation}`"));
    }
    refuse(format!("this module has no codec `{codec_id}` for operation `{operation}`"));
}

/// A text field the operation cannot run without.
pub fn required_text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| refuse(format!("the request has no `{key}`")));
}

pub fn grid(request: &Value) -> Option<[usize; 2]>
{
    let value = request.get("grid")?;
    if value.is_null()
    {
        return None;
    }
    let sizes: Option<Vec<usize>> = value.as_array().and_then(|sizes| {
        return sizes
            .iter()
            .map(|size| size.as_u64().and_then(|size| usize::try_from(size).ok()))
            .collect();
    });
    let Some(&[columns, rows]) = sizes.as_deref() else
    {
        refuse("`grid` must be two whole numbers, [columns, rows]");
    };
    return Some([columns, rows]);
}

pub fn decode_hex(text: &str) -> Option<Vec<u8>>
{
    let bytes = text.as_bytes();
    if bytes.len().rem_euclid(2) != 0
    {
        return None;
    }
    let nibble = |byte: u8| -> Option<u8>
    {
        return match byte
        {
            b'0'..=b'9' => Some(byte.saturating_sub(b'0')),
            b'a'..=b'f' => Some(byte.saturating_sub(b'a').saturating_add(10)),
            b'A'..=b'F' => Some(byte.saturating_sub(b'A').saturating_add(10)),
            _ => None,
        };
    };
    let mut out = Vec::with_capacity(bytes.len().checked_div(2)?);
    for pair in bytes.chunks_exact(2)
    {
        let high = nibble(*pair.first()?)?;
        let low = nibble(*pair.get(1)?)?;
        out.push(high.checked_shl(4)? | low);
    }
    return Some(out);
}

pub fn encode_hex(bytes: &[u8]) -> String
{
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes
    {
        let high = usize::from(byte >> 4);
        let low = usize::from(byte & 0x0f);
        if let (Some(&high_char), Some(&low_char)) = (DIGITS.get(high), DIGITS.get(low))
        {
            text.push(char::from(high_char));
            text.push(char::from(low_char));
        }
    }
    return text;
}
