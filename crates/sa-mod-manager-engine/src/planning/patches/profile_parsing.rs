//! Reading a profile's `patches` map into validated line and key operations.

use super::{BTreeMap, LinePatch, AppError, PatchOperation, byte_operations};

/// Read a profile's `patches` map: target path -> ordered line operations.
pub fn parse_profile_patches(
    extra: &BTreeMap<String, serde_json::Value>,
) -> Result<BTreeMap<String, Vec<LinePatch>>, AppError>
{
    let Some(value) = extra.get("patches") else {
        return Ok(BTreeMap::new());
    };
    let Some(object) = value.as_object() else {
        return Err(AppError::Usage(
            "profile patches must be an object mapping target paths to operation lists".to_string(),
        ));
    };
    let mut patches = BTreeMap::new();
    for (target, operations) in object
    {
        let Some(array) = operations.as_array() else {
            return Err(AppError::Usage(format!(
                "patch target `{target}` must be an array of line operations"
            )));
        };
        let mut parsed = Vec::new();
        for operation in array
        {
            parsed.push(parse_line_patch(operation).map_err(|message| {
                AppError::Usage(format!("patch target `{target}`: {message}"))
            })?);
        }
        patches.insert(target.clone(), parsed);
    }
    return Ok(patches);
}

pub(super) fn parse_line_patch(value: &serde_json::Value) -> Result<LinePatch, String>
{
    let Some(object) = value.as_object() else {
        return Err("each operation must be an object".to_string());
    };
    let Some(operation) = object.get("op").and_then(serde_json::Value::as_str) else {
        return Err("operation is missing `op`".to_string());
    };
    let inline_text = |field: &str| {
        object
            .get(field)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };
    let match_text = inline_text("match");
    let line = inline_text("line");
    let key = object
        .get("key")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|key| !key.is_empty())
        .map(str::to_string);
    let value = inline_text("value").or_else(|| return inline_text("with"));
    let place = inline_text("at").map(|text| {
        let digits = text.trim().trim_start_matches("0x");
        return usize::from_str_radix(digits, 16).map_err(|_| return format!("`at`: `{text}` is no place in hex"));
    });
    let place = place.transpose()?;
    let section = object
        .get("section")
        .and_then(serde_json::Value::as_str)
        .map(normalize_section_name)
        .filter(|section| !section.is_empty());
    // dispatch-table: allow: patch operation schema vocabulary
    let operation = match operation
    {
        "replace-line" => PatchOperation::ReplaceLine,
        "remove-line" => PatchOperation::RemoveLine,
        "insert-after" => PatchOperation::InsertAfter,
        "append-line" => PatchOperation::AppendLine,
        "set-key" => PatchOperation::SetKey,
        "remove-key" => PatchOperation::RemoveKey,
        "replace-bytes" => PatchOperation::ReplaceBytes,
        other => {
            return Err(format!(
                "unknown op `{other}`; expected replace-line, remove-line, insert-after, append-line, set-key, remove-key or replace-bytes"
            ));
        }
    };
    validate_line_patch(
        operation,
        PatchFields {
            match_text: match_text.as_deref(),
            line: line.as_deref(),
            key: key.as_deref(),
            value: value.as_deref(),
        },
    )?;
    return Ok(LinePatch {
        operation,
        match_text,
        line,
        key,
        value,
        section,
        place,
    });
}

pub(super) fn validate_line_patch(operation: PatchOperation, fields: PatchFields<'_>) -> Result<(), String>
{
    match operation
    {
        PatchOperation::SetKey =>
        {
            if fields.key.is_none()
            {
                return Err("set-key needs a non-empty `key`".to_string());
            }
            if fields.value.is_none()
            {
                return Err("set-key needs a `value`".to_string());
            }
        }
        PatchOperation::RemoveKey =>
        {
            if fields.key.is_none()
            {
                return Err("remove-key needs a non-empty `key`".to_string());
            }
        }
        PatchOperation::ReplaceBytes => return byte_operations::validate(fields.match_text, fields.value),
        _ => return validate_line_operation(operation, fields),
    }
    return Ok(());
}

/// The raw fields one operation object may carry, grouped for validation.
pub(super) struct PatchFields<'a>
{
    pub(super) match_text: Option<&'a str>,
    pub(super) line: Option<&'a str>,
    pub(super) key: Option<&'a str>,
    pub(super) value: Option<&'a str>,
}

pub(super) fn validate_line_operation(operation: PatchOperation, fields: PatchFields<'_>) -> Result<(), String>
{
    let needs_match = operation != PatchOperation::AppendLine;
    let needs_line = operation != PatchOperation::RemoveLine;
    let match_text = fields.match_text.map(str::trim).unwrap_or_default();
    if needs_match && match_text.is_empty()
    {
        return Err(format!(
            "{} needs a non-empty `match`",
            operation_name(operation)
        ));
    }
    if needs_line && fields.line.is_none()
    {
        return Err(format!("{} needs a `line`", operation_name(operation)));
    }
    return Ok(());
}

pub(super) fn operation_name(operation: PatchOperation) -> &'static str
{
    return match operation
    {
        PatchOperation::ReplaceLine => "replace-line",
        PatchOperation::RemoveLine => "remove-line",
        PatchOperation::InsertAfter => "insert-after",
        PatchOperation::AppendLine => "append-line",
        PatchOperation::SetKey => "set-key",
        PatchOperation::RemoveKey => "remove-key",
        PatchOperation::ReplaceBytes => "replace-bytes",
    };
}

/// Section names are accepted with or without their surrounding brackets.
pub(super) fn normalize_section_name(value: &str) -> String
{
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(trimmed);
    return inner.trim().to_string();
}
