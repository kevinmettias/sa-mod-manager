use crate::prelude::*;

/// One edit a profile applies after materialization. Line operations match a
/// line by substring; key operations understand the common key/value line
/// shape (`key=value`, `key: value`, `key value...`) and optional `[Section]`
/// scopes. Game-specific understanding of the value lives in the rule the user
/// writes, not in the manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchOperation
{
    ReplaceLine,
    RemoveLine,
    InsertAfter,
    AppendLine,
    /// Replace a key's existing line, or append the key when it is absent.
    SetKey,
    /// Remove every line carrying a key (within its section when given).
    RemoveKey,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinePatch
{
    pub(crate) operation: PatchOperation,
    pub(crate) match_text: Option<String>,
    pub(crate) line: Option<String>,
    /// Key operations: the key to match (exact, case-sensitive).
    pub(crate) key: Option<String>,
    /// `set-key`: the replacement key line (INI value, or the whole remainder).
    pub(crate) value: Option<String>,
    /// Key operations: restrict the match to one `[Section]`.
    pub(crate) section: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PatchOutcome
{
    pub(crate) text: String,
    /// Number of line edits that matched and were applied.
    pub(crate) applied: usize,
    /// Match strings that found nothing; reported, never silently ignored.
    pub(crate) unmatched: Vec<String>,
}

/// Read a profile's `patches` map: target path -> ordered line operations.
pub(crate) fn parse_profile_patches(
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

fn parse_line_patch(value: &serde_json::Value) -> Result<LinePatch, String>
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
    let value = inline_text("value");
    let section = object
        .get("section")
        .and_then(serde_json::Value::as_str)
        .map(normalize_section_name)
        .filter(|section| !section.is_empty());
    let operation = match operation
    {
        "replace-line" => PatchOperation::ReplaceLine,
        "remove-line" => PatchOperation::RemoveLine,
        "insert-after" => PatchOperation::InsertAfter,
        "append-line" => PatchOperation::AppendLine,
        "set-key" => PatchOperation::SetKey,
        "remove-key" => PatchOperation::RemoveKey,
        other => {
            return Err(format!(
                "unknown op `{other}`; expected replace-line, remove-line, insert-after, append-line, set-key or remove-key"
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
    });
}

fn validate_line_patch(operation: PatchOperation, fields: PatchFields<'_>) -> Result<(), String>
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
        _ => return validate_line_operation(operation, fields),
    }
    return Ok(());
}

/// The raw fields one operation object may carry, grouped for validation.
struct PatchFields<'a>
{
    match_text: Option<&'a str>,
    line: Option<&'a str>,
    key: Option<&'a str>,
    value: Option<&'a str>,
}

fn validate_line_operation(operation: PatchOperation, fields: PatchFields<'_>) -> Result<(), String>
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

fn operation_name(operation: PatchOperation) -> &'static str
{
    return match operation
    {
        PatchOperation::ReplaceLine => "replace-line",
        PatchOperation::RemoveLine => "remove-line",
        PatchOperation::InsertAfter => "insert-after",
        PatchOperation::AppendLine => "append-line",
        PatchOperation::SetKey => "set-key",
        PatchOperation::RemoveKey => "remove-key",
    };
}

/// Section names are accepted with or without their surrounding brackets.
fn normalize_section_name(value: &str) -> String
{
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(trimmed);
    return inner.trim().to_string();
}

pub(crate) fn apply_line_patches(text: &str, patches: &[LinePatch]) -> PatchOutcome
{
    // Decoding keeps a UTF-8 byte-order mark so the file round-trips, but it is
    // not whitespace: left in place it hides the first line from header, key
    // and exact-line matching (`\u{feff}[PROXY]` is no header, so set-key would
    // append a duplicate section). Patch the text without it, then restore it.
    if let Some(body) = text.strip_prefix('\u{feff}')
    {
        let mut outcome = apply_line_patches_to_unmarked_text(body, patches);
        outcome.text.insert(0, '\u{feff}');
        return outcome;
    }
    return apply_line_patches_to_unmarked_text(text, patches);
}

fn apply_line_patches_to_unmarked_text(text: &str, patches: &[LinePatch]) -> PatchOutcome
{
    let ended_with_newline = text.ends_with('\n');
    // `str::lines` strips a trailing `\r`, so patched output would otherwise
    // silently convert a CRLF config to LF. Preserve the file's convention.
    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // A preset mix is a run of `set-key` patches, often thousands of them. The
    // per-patch scan below is O(patches × lines); index the key lines once for
    // that case so a large config does not take minutes.
    if has_all_set_key_patches(patches)
    {
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let default_separator = inferred_separator(text);
        let applied = apply_set_key_patches(&mut lines, patches, default_separator);
        let mut result = lines.join(line_ending);
        if ended_with_newline && !result.is_empty()
        {
            result.push_str(line_ending);
        }
        return PatchOutcome {
            text: result,
            applied: applied.applied,
            unmatched: applied.unmatched,
        };
    }
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut applied = 0usize;
    let mut unmatched = Vec::new();
    let default_separator = inferred_separator(text);
    for patch in patches
    {
        let needle = patch.match_text.as_deref().unwrap_or_default();
        match patch.operation
        {
            PatchOperation::ReplaceLine => {
                let hit = replace_matching_lines(
                    &mut lines,
                    needle,
                    &patch.line.clone().unwrap_or_default(),
                );
                if hit == 0
                {
                    unmatched.push(needle.to_string());
                }
                applied += hit;
            }
            PatchOperation::RemoveLine =>
            {
                remove_matching_lines(&mut lines, needle, &mut unmatched, &mut applied);
            }
            PatchOperation::InsertAfter => {
                let hit = insert_after_matching_lines(
                    &mut lines,
                    needle,
                    &patch.line.clone().unwrap_or_default(),
                );
                if hit == 0
                {
                    unmatched.push(needle.to_string());
                }
                applied += hit;
            }
            PatchOperation::AppendLine => {
                lines.push(patch.line.clone().unwrap_or_default());
                applied += 1;
            }
            PatchOperation::SetKey => {
                try_apply_set_key(&mut lines, patch, default_separator);
                applied += 1;
            }
            PatchOperation::RemoveKey => {
                let removed = remove_key_lines(&mut lines, patch);
                if removed == 0
                {
                    unmatched.push(patch_label(patch));
                }
                applied += removed;
            }
        }
    }
    let mut result = lines.join(line_ending);
    if ended_with_newline && !result.is_empty()
    {
        result.push_str(line_ending);
    }
    return PatchOutcome {
        text: result,
        applied,
        unmatched,
    };
}

/// Apply line operations in order. A `replace-line`/`remove-line`/`insert-after`
/// applies to every matching line; an unmatched match is reported instead of
/// failing the run, so a patch survives a mod update that moved a line.
/// Whether every patch is a `set-key`, the shape a preset mix always produces.
fn has_all_set_key_patches(patches: &[LinePatch]) -> bool
{
    if patches.is_empty()
    {
        return false;
    }
    return patches
        .iter()
        .all(|patch| patch.operation == PatchOperation::SetKey);
}

/// The separator a newly inserted key uses: `=` in files that already use it
/// (INI/CFG), whitespace otherwise (handling.dat and other token tables).
fn inferred_separator(text: &str) -> &'static str
{
    for line in text.lines()
    {
        if line.contains('=')
        {
            return "=";
        }
    }
    return " ";
}

/// Replace every line containing `needle`; returns how many changed.
fn replace_matching_lines(lines: &mut [String], needle: &str, replacement: &str) -> usize
{
    let mut changed = 0;
    for line in lines
    {
        if line.contains(needle)
        {
            *line = replacement.to_string();
            changed += 1;
        }
    }
    return changed;
}

/// Remove every line containing `needle`, recording a miss or the hit count.
fn remove_matching_lines(
    lines: &mut Vec<String>,
    needle: &str,
    unmatched: &mut Vec<String>,
    applied: &mut usize,
)
{
    let before = lines.len();
    lines.retain(|line| !line.contains(needle));
    let removed = before - lines.len();
    if removed == 0
    {
        unmatched.push(needle.to_string());
    }
    *applied += removed;
}

/// The pieces of a `key <separator> value` line. The original separator text is
/// kept so a replacement preserves the file's spacing style.
struct KeyLineParts<'a>
{
    prefix: &'a str,
    key: &'a str,
    separator: &'a str,
    value: &'a str,
}

/// Insert `replacement` after every line containing `needle`.
fn insert_after_matching_lines(lines: &mut Vec<String>, needle: &str, replacement: &str) -> usize
{
    let mut inserted_count = 0;
    let mut inserted = Vec::with_capacity(lines.len());
    for line in std::mem::take(lines)
    {
        let matches = line.contains(needle);
        inserted.push(line);
        if matches
        {
            inserted.push(replacement.to_string());
            inserted_count += 1;
        }
    }
    *lines = inserted;
    return inserted_count;
}

fn patch_label(patch: &LinePatch) -> String
{
    let key = patch.key.as_deref().unwrap_or_default();
    return match patch.section.as_deref()
    {
        Some(section) => format!("[{section}] {key}"),
        None => key.to_string(),
    };
}

/// The key and value of one key/value line, using the same grammar patches
/// apply. Lets a conflict diff become a ready-to-apply `set-key` operation.
pub(crate) fn key_value_of_line(line: &str) -> Option<(String, String)>
{
    let parts = parse_key_line(line)?;
    return Some((parts.key.to_string(), parts.value.to_string()));
}

fn is_section_match(wanted: Option<&str>, current: Option<&str>) -> bool
{
    return match wanted
    {
        None => true,
        Some(wanted) => current.is_some_and(|current| current.eq_ignore_ascii_case(wanted)),
    };
}
