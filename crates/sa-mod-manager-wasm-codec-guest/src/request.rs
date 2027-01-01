//! What a request holds: its fields, and bytes written as hexadecimal.

use crate::failure::refuse;
use sa_mod_manager_plugin_contract::request::{CODEC_ID, OPERATION};
use serde_json::Value;

pub use sa_mod_manager_plugin_contract::encode_hex;

/// A text field, empty when it is absent.
pub fn text<'a>(request: &'a Value, key: &str) -> &'a str
{
    return request.get(key).and_then(Value::as_str).unwrap_or_default();
}

/// The operation the host asks for.
pub fn operation(request: &Value) -> &str
{
    return text(request, OPERATION);
}

/// Refuse an operation the module does not have.
pub fn refuse_operation(request: &Value) -> !
{
    let operation = operation(request);
    let codec_id = text(request, CODEC_ID);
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

/// The names the host asks for, in lower case, or `None` when it wants all there
/// are.
pub fn names(request: &Value) -> Option<Vec<String>>
{
    let names = request.get("names")?.as_array()?;
    return Some(names.iter().filter_map(Value::as_str).map(str::to_ascii_lowercase).collect());
}

/// What is smaller than this can be left out of the answer; 0 when all of it is wanted.
pub fn least(request: &Value) -> f32
{
    // cast: allow a size in metres needs no more digits than an f32 has
    return request.get("least").and_then(Value::as_f64).map_or(0.0, |least| return least as f32);
}

/// Of a texture with a side longer than this a smaller size is enough. `None` when the largest
/// one is wanted.
pub fn longest(request: &Value) -> Option<u32>
{
    return request.get("longest").and_then(Value::as_u64).and_then(|longest| return u32::try_from(longest).ok());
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

/// The bytes a hexadecimal text stands for; `None` when it is not one.
#[must_use]
pub fn decode_hex(text: &str) -> Option<Vec<u8>>
{
    return sa_mod_manager_plugin_contract::decode_hex(text).ok();
}
