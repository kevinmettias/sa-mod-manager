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

fn apply_set_key_patches(
    lines: &mut Vec<String>,
    patches: &[LinePatch],
    default_separator: &str,
) -> SetKeyPatchResult
{
    let mut by_key: BTreeMap<(Option<String>, String), Vec<usize>> = BTreeMap::new();
    let mut current_section: Option<String> = None;
    let mut sections_present: BTreeSet<String> = BTreeSet::new();
    for (index, line) in lines.iter().enumerate()
    {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            sections_present.insert(section.to_ascii_lowercase());
            continue;
        }
        let Some(parts) = parse_key_line(line) else {
            continue;
        };
        by_key
            .entry((
                current_section
                    .as_ref()
                    .map(|section| section.to_ascii_lowercase()),
                parts.key.to_ascii_lowercase(),
            ))
            .or_default()
            .push(index);
    }
    let mut applied = 0usize;
    // Keys queued for insertion, in patch order: (section, key, value, the
    // section the line lands in). Like the sequential path, a later patch sees
    // what an earlier one inserted, so `K=1 [A]` then `K=2 [A]` yields one
    // `K=2`, not a stale first `K=1`. A section-less insert is appended at the
    // end of the file, so it lands in whichever section is last there by
    // then: the file's own last section, or one an earlier insert creates.
    let mut trailing_section: Option<String> = current_section.clone();
    let mut inserts: Vec<PendingInsert<'_>> = Vec::new();
    for patch in patches
    {
        let key = patch.key.as_deref().unwrap_or_default();
        let value = patch.value.as_deref().unwrap_or_default();
        let mut matched_insert = false;
        for insert in inserts.iter_mut()
        {
            if insert.key.eq_ignore_ascii_case(key)
                && is_section_match(patch.section.as_deref(), insert.created_section.as_deref())
            {
                insert.value = value;
                matched_insert = true;
            }
        }
        let indices: Vec<usize> = match patch.section.as_deref()
        {
            Some(section) =>
            {
                by_key
                    .get(&(
                        Some(section.to_ascii_lowercase()),
                        key.to_ascii_lowercase(),
                    ))
                    .cloned()
                    .unwrap_or_default()
            }
            None => by_key
                .iter()
                .filter(|((_, candidate), _)| candidate.eq_ignore_ascii_case(key))
                .flat_map(|(_, indices)| indices.iter().copied())
                .collect(),
        };
        if indices.is_empty() && !matched_insert
        {
            let lands_in = pending_insert_section(
                patch.section.as_deref(),
                &mut sections_present,
                &mut trailing_section,
            );
            inserts.push(PendingInsert {
                section: patch.section.as_deref(),
                key,
                value,
                created_section: lands_in,
            });
            applied += 1;
            continue;
        }
        for index in indices
        {
            let Some(parts) = parse_key_line(&lines[index]) else {
                continue;
            };
            lines[index] = format!(
                "{}{}{}{}",
                parts.prefix, parts.key, parts.separator, value
            );
        }
        applied += 1;
    }
    for PendingInsert { section, key, value, .. } in inserts
    {
        insert_key_line(
            lines,
            InsertedKey {
                key,
                value,
                section,
                separator: default_separator,
            },
        );
    }
    return SetKeyPatchResult { applied, unmatched: Vec::new() };
}

/// Where a not-yet-written insert lands, creating a missing section at the end.
fn pending_insert_section(
    section: Option<&str>,
    sections_present: &mut BTreeSet<String>,
    trailing_section: &mut Option<String>,
) -> Option<String>
{
    let Some(section) = section else {
        return trailing_section.clone();
    };
    if sections_present.insert(section.to_ascii_lowercase())
    {
        *trailing_section = Some(section.to_string());
    }
    return Some(section.to_string());
}

/// Replace every matching key line (within the requested section) or append the
/// key when none matched. Returns whether the file was changed.
/// Apply a whole run of `set-key` patches with one index of the key lines.
struct SetKeyPatchResult
{
    applied: usize,
    unmatched: Vec<String>,
}

/// Semantics match [`try_apply_set_key`]: every matching line in scope is replaced,
/// and a key with no match is inserted by the normal placement rules.
/// A key this pass has inserted but not yet written to the text.
struct PendingInsert<'a>
{
    section: Option<&'a str>,
    key: &'a str,
    value: &'a str,
    created_section: Option<String>,
}

fn try_apply_set_key(lines: &mut Vec<String>, patch: &LinePatch, default_separator: &str) -> bool
{
    let key = patch.key.as_deref().unwrap_or_default();
    let value = patch.value.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let mut replaced = false;
    for line in lines.iter_mut()
    {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            continue;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            continue;
        }
        let Some(parts) = parse_key_line(line) else {
            continue;
        };
        if !parts.key.eq_ignore_ascii_case(key)
        {
            continue;
        }
        let replacement = format!("{}{}{}{}", parts.prefix, parts.key, parts.separator, value);
        *line = replacement;
        replaced = true;
    }
    if !replaced
    {
        insert_key_line(
            lines,
            InsertedKey {
                key,
                value,
                section: wanted_section,
                separator: default_separator,
            },
        );
    }
    return true;
}

fn remove_key_lines(lines: &mut Vec<String>, patch: &LinePatch) -> usize
{
    let key = patch.key.as_deref().unwrap_or_default();
    let wanted_section = patch.section.as_deref();
    let mut current_section: Option<String> = None;
    let before = lines.len();
    lines.retain(|line| {
        if let Some(section) = section_header_name(line)
        {
            current_section = Some(section.to_string());
            return true;
        }
        if !is_section_match(wanted_section, current_section.as_deref())
        {
            return true;
        }
        let Some(parts) = parse_key_line(line) else {
            return true;
        };
        return !parts.key.eq_ignore_ascii_case(key);
    });
    return before - lines.len();
}

/// Split a key/value line into its parts, accepting `key=value`,
/// `key: value` (colon only before the first whitespace) and
/// whitespace-separated token tables. Comments and section headers are skipped.
fn parse_key_line(line: &str) -> Option<KeyLineParts<'_>>
{
    let trimmed = line.trim_start();
    let is_special = trimmed.is_empty()
        || trimmed.starts_with('[')
        || trimmed.starts_with('#')
        || trimmed.starts_with(';')
        || trimmed.starts_with("//");
    if is_special
    {
        return None;
    }
    let prefix = &line[..line.len() - trimmed.len()];
    if let Some(index) = trimmed.find('=')
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    // A ':' is only a key separator before the first whitespace; a later one is
    // part of the value (a URL or a Windows path).
    let colon = trimmed
        .find(':')
        .filter(|index| !trimmed[..*index].contains(char::is_whitespace));
    if let Some(index) = colon
    {
        return split_key_parts(prefix, trimmed, index, 1);
    }
    let token_end = trimmed.find(char::is_whitespace)?;
    let key = &trimmed[..token_end];
    let rest = &trimmed[token_end..];
    let separator_len = rest.len() - rest.trim_start().len();
    return Some(KeyLineParts {
        prefix,
        key,
        separator: &rest[..separator_len],
        value: &rest[separator_len..],
    });
}

/// One key line to append when no existing line matched.
struct InsertedKey<'a>
{
    key: &'a str,
    value: &'a str,
    section: Option<&'a str>,
    separator: &'a str,
}

fn split_key_parts<'a>(
    prefix: &'a str,
    trimmed: &'a str,
    index: usize,
    separator_len: usize,
) -> Option<KeyLineParts<'a>>
{
    let key = trimmed[..index].trim_end();
    if key.is_empty()
    {
        return None;
    }
    let value_start = index + separator_len;
    let value = trimmed[value_start..].trim_start();
    let separator_end = value_start + (trimmed[value_start..].len() - value.len());
    return Some(KeyLineParts {
        prefix,
        key,
        separator: &trimmed[key.len()..separator_end],
        value,
    });
}

fn insert_key_line(lines: &mut Vec<String>, inserted: InsertedKey<'_>)
{
    let new_line = format!("{}{}{}", inserted.key, inserted.separator, inserted.value);
    let Some(section) = inserted.section else {
        lines.push(new_line);
        return;
    };
    let mut header_index: Option<usize> = None;
    let mut insert_at = lines.len();
    for (index, line) in lines.iter().enumerate()
    {
        let Some(name) = section_header_name(line) else {
            continue;
        };
        if header_index.is_some()
        {
            insert_at = index;
            break;
        }
        if name.eq_ignore_ascii_case(section)
        {
            header_index = Some(index);
        }
    }
    if header_index.is_some()
    {
        lines.insert(insert_at, new_line);
        return;
    }
    // The section does not exist yet: add it at the end so the key has a home.
    if !lines.is_empty()
    {
        lines.push(String::new());
    }
    lines.push(format!("[{section}]"));
    lines.push(new_line);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the patch outcome under judgment is what these name.
    const SAMPLE_APPLIED: usize = 2;
    const SAMPLE_APPLIED_WIDE: usize = 4;
    const SAMPLE_APPLIED_NARROW: usize = 3;

    #[test]
    fn key_and_section_matching_ignores_case_and_keeps_file_spelling()
    {
        let text = "[GENERAL]\nQuality=1\n[Episodes]\nQuality=2\n";
        // The indexed all-set-key path, with the patch spelling differing.
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(PatchOperation::SetKey, "QUALITY", Some("3"), Some("general")),
                key_patch(PatchOperation::SetKey, "Quality", Some("4"), Some("EPISODES")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED);
        assert_eq!(outcome.text, "[GENERAL]\nQuality=3\n[Episodes]\nQuality=4\n");

        // The sequential path (a non-set-key patch forces it) matches the same way.
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(PatchOperation::SetKey, "quality", Some("7"), Some("episodes")),
                patch_document(PatchOperation::AppendLine, None, Some("END")),
            ],
        );
        assert_eq!(outcome.text, "[GENERAL]\nQuality=1\n[Episodes]\nQuality=7\nEND\n");

        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::RemoveKey, "quality", None, Some("GENERAL"))],
        );
        assert_eq!(outcome.text, "[GENERAL]\n[Episodes]\nQuality=2\n");

        // A missing key lands in the existing section whatever its case.
        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::SetKey, "NewKey", Some("1"), Some("general"))],
        );
        assert_eq!(
            outcome.text,
            "[GENERAL]\nQuality=1\nNewKey=1\n[Episodes]\nQuality=2\n"
        );
    }

    #[test]
    fn replace_remove_insert_and_append_apply_in_order()
    {
        let text = "APC 1\nBUFFALO 2\nPOLICE 3\n";
        let outcome = apply_line_patches(
            text,
            &[
                patch_document(PatchOperation::ReplaceLine, Some("APC"), Some("APC 9")),
                patch_document(PatchOperation::RemoveLine, Some("BUFFALO"), None),
                patch_document(PatchOperation::InsertAfter, Some("POLICE"), Some("TAXI 4")),
                patch_document(PatchOperation::AppendLine, None, Some("END")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED_WIDE);
        assert!(outcome.unmatched.is_empty());
        assert_eq!(outcome.text, "APC 9\nPOLICE 3\nTAXI 4\nEND\n");
    }

    #[test]
    fn unmatched_lines_are_reported_not_fatal()
    {
        let outcome = apply_line_patches(
            "one\ntwo\n",
            &[patch_document(PatchOperation::ReplaceLine, Some("absent"), Some("x"))],
        );
        assert_eq!(outcome.applied, 0);
        assert_eq!(outcome.unmatched, vec!["absent".to_string()]);
        assert_eq!(outcome.text, "one\ntwo\n");
    }

    #[test]
    fn set_key_replaces_in_its_section_and_appends_missing_keys()
    {
        let text = "[Audio]\nVolume=0.5\nMusic=0.8\n\n[Video]\nVolume=1.0\n";
        let outcome = apply_line_patches(
            text,
            &[
                key_patch(
                    PatchOperation::SetKey,
                    "Volume",
                    Some("0.9"),
                    Some("Audio"),
                ),
                key_patch(PatchOperation::SetKey, "Fov", Some("75"), Some("Video")),
                key_patch(PatchOperation::RemoveKey, "Music", None, Some("Audio")),
            ],
        );
        assert_eq!(outcome.applied, SAMPLE_APPLIED_NARROW);
        assert!(outcome.unmatched.is_empty());
        // Only the Audio Volume changed; Video keeps its own value.
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            outcome.text,
            "[Audio]\nVolume=0.9\n\n[Video]\nVolume=1.0\nFov=75\n"
        );
    }

    #[test]
    fn set_key_preserves_whitespace_token_tables()
    {
        let text = "INFERNUS 1300.0 0.5\nBANSHEE 1200.0 0.5\n";
        let outcome = apply_line_patches(
            text,
            &[key_patch(
                PatchOperation::SetKey,
                "INFERNUS",
                Some("1400.0 0.6"),
                None,
            )],
        );
        assert_eq!(outcome.text, "INFERNUS 1400.0 0.6\nBANSHEE 1200.0 0.5\n"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(outcome.applied, 1);
    }

    #[test]
    fn key_operations_parse_from_profile_extra_and_validate()
    {
        let extra: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"enbseries.ini":[{"op":"set-key","key":"EnableProxyLibrary","value":"true","section":"[PROXY]"},{"op":"remove-key","key":"Obsolete"}]}}"#,
        )
        .fixture("parse extra");
        let patches = parse_profile_patches(&extra).fixture("valid key patches");
        let proxy = &patches["enbseries.ini"][0];
        assert_eq!(proxy.operation, PatchOperation::SetKey);
        assert_eq!(proxy.key.as_deref(), Some("EnableProxyLibrary"));
        assert_eq!(proxy.value.as_deref(), Some("true"));
        assert_eq!(proxy.section.as_deref(), Some("PROXY"));
        assert_eq!(patches["enbseries.ini"][1].operation, PatchOperation::RemoveKey);

        let missing_value: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"x.ini":[{"op":"set-key","key":"A"}]}}"#,
        )
        .fixture("parse extra");
        assert!(parse_profile_patches(&missing_value).is_err());
    }

    #[test]
    fn patches_parse_from_profile_extra_and_reject_bad_operations()
    {
        let extra: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"common/data/handling.dat":[{"op":"replace-line","match":"APC","line":"APC 9"}]}}"#,
        )
        .fixture("parse extra");
        let patches = parse_profile_patches(&extra).fixture("valid patches");
        assert_eq!(patches["common/data/handling.dat"].len(), 1);

        let bad: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"x":[{"op":"explode"}]}}"#,
        )
        .fixture("parse extra");
        assert!(parse_profile_patches(&bad).is_err());
    }

    /// Two `set-key` values and their optional sections, in application order.
    const SAMPLE_SET_KEY_MIXES: [[(&str, Option<&str>); 2]; 4] = [
        [("1", Some("A")), ("2", Some("A"))],
        [("1", Some("A")), ("2", None)],
        [("1", None), ("2", None)],
        // A section-less insert lands at the end of the file, inside its last
        // section `[A]`, so a later `K [A]` replaces it.
        [("1", None), ("2", Some("A"))],
    ];

    #[test]
    fn a_later_set_key_replaces_a_key_an_earlier_one_inserted()
    {
        // `set-key K=1 [A]` then `set-key K=2 [A]` on a file without K: the
        // sequential path inserts K=1 and then replaces it. The all-set-key
        // fast path resolved both against the original file, inserted both,
        // and INI readers take the first value, so the stale K=1 won.
        let set = |value: &str, section: Option<&str>| {
            return key_patch(PatchOperation::SetKey, "K", Some(value), section);
        };
        let text = "[A]\nX=0\n";
        let fast = apply_line_patches(text, &[set("1", Some("A")), set("2", Some("A"))]);
        assert_eq!(fast.text, "[A]\nX=0\nK=2\n");

        // The fast path must agree with the sequential one (forced here by a
        // trailing append) for every mix, including a section-less set-key
        // that also matches a key inserted into a section.
        let append = LinePatch {
            operation: PatchOperation::AppendLine,
            match_text: None,
            line: Some("; end".to_string()),
            key: None,
            value: None,
            section: None,
        };
        for mix in SAMPLE_SET_KEY_MIXES
        {
            let patches: Vec<LinePatch> = mix
                .iter()
                .map(|(value, section)| set(value, *section))
                .collect();
            let fast = apply_line_patches(text, &patches);
            let mut with_append = patches.clone();
            with_append.push(append.clone());
            let sequential = apply_line_patches(text, &with_append);
            assert_eq!(
                format!("{}; end\n", fast.text),
                sequential.text,
                "fast and sequential paths agree for {patches:?}"
            );
        }
    }

    #[test]
    fn a_utf8_byte_order_mark_does_not_hide_the_first_section_or_key()
    {
        // Notepad saves UTF-8 with a BOM, which decoding keeps. It is not
        // whitespace, so `\u{feff}[PROXY]` was not read as a header: set-key
        // appended a duplicate [PROXY] section and left the real one alone.
        let text = "\u{feff}[PROXY]\r\nEnableProxyLibrary=false\r\n";
        let set = key_patch(PatchOperation::SetKey, "EnableProxyLibrary", Some("true"), Some("PROXY"));
        let fast = apply_line_patches(text, std::slice::from_ref(&set));
        assert_eq!(fast.text, "\u{feff}[PROXY]\r\nEnableProxyLibrary=true\r\n");

        // A mixed batch takes the sequential path; it must agree.
        let append = LinePatch {
            operation: PatchOperation::AppendLine,
            match_text: None,
            line: Some("; patched".to_string()),
            key: None,
            value: None,
            section: None,
        };
        let sequential = apply_line_patches(text, &[set, append]);
        assert_eq!(
            sequential.text,
            "\u{feff}[PROXY]\r\nEnableProxyLibrary=true\r\n; patched\r\n"
        );

        // The first key of a section-less file is found too.
        let first_key = apply_line_patches(
            "\u{feff}Key=1\nOther=2\n",
            &[key_patch(PatchOperation::SetKey, "Key", Some("9"), None)],
        );
        assert_eq!(first_key.text, "\u{feff}Key=9\nOther=2\n");
    }

    #[test]
    fn patching_preserves_windows_line_endings()
    {
        let text = "[A]\r\nK=1\r\nOther=x\r\n";
        let outcome = apply_line_patches(
            text,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2\r\nOther=x\r\n");

        // A CRLF file without a final newline stays without one.
        let outcome = apply_line_patches(
            "[A]\r\nK=1",
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2");

        // A mixed set-key batch uses the fast path and must preserve CRLF too.
        let outcome = apply_line_patches(
            "[A]\r\nK=1\r\nJ=1\r\n",
            &[
                key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A")),
                key_patch(PatchOperation::SetKey, "J", Some("2"), Some("A")),
            ],
        );
        assert_eq!(outcome.text, "[A]\r\nK=2\r\nJ=2\r\n");
    }

    #[test]
    fn degenerate_and_hostile_inputs_never_lose_unrelated_lines()
    {
        // Duplicate keys: every occurrence in scope is replaced, and the patch
        // is counted once.
        let duplicate = "[A]\nK=1\nMid=x\nK=1\n";
        let outcome = apply_line_patches(
            duplicate,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.applied, 1);
        assert_eq!(outcome.text, "[A]\nK=2\nMid=x\nK=2\n");

        // A missing final newline stays missing.
        let truncated = "[A]\nK=1";
        let outcome = apply_line_patches(
            truncated,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\nK=2");

        // A malformed section header is ordinary text, not a scope boundary.
        let malformed = "[A]\n[SECTION\nK=1\n";
        let outcome = apply_line_patches(
            malformed,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("A"))],
        );
        assert_eq!(outcome.text, "[A]\n[SECTION\nK=2\n");

        // A patch for a section that does not exist appends that section
        // without touching the existing content.
        let missing_section = "[A]\nK=1\n";
        let outcome = apply_line_patches(
            missing_section,
            &[key_patch(PatchOperation::SetKey, "K", Some("2"), Some("B"))],
        );
        assert!(outcome.text.starts_with("[A]\nK=1\n"), "{}", outcome.text);
        assert!(outcome.text.contains("[B]\nK=2"), "{}", outcome.text);
        assert_eq!(outcome.applied, 1);

        // A mixed batch keeps patch order: the line replacement runs first and
        // the key patch sees the resulting text.
        let mixed = "[A]\nK=old\nOther=1\n";
        let outcome = apply_line_patches(
            mixed,
            &[
                patch_document(
                    PatchOperation::ReplaceLine,
                    Some("Other=1"),
                    Some("Other=2"),
                ),
                key_patch(PatchOperation::SetKey, "K", Some("new"), Some("A")),
            ],
        );
        assert_eq!(outcome.text, "[A]\nK=new\nOther=2\n");
    }

    const KEY_COUNT: usize = 20_000;
    const TIME_LIMIT: std::time::Duration = std::time::Duration::from_secs(20);
    #[test]
    fn a_large_preset_mix_is_indexed_not_quadratic()
    {
        let mut base = String::from("[SECTION]
");
        for index in 0..KEY_COUNT
        {
            base.push_str(&format!("Key{index}=base{index}
"));
        }
        let patches: Vec<LinePatch> = (0..KEY_COUNT)
            .step_by(SAMPLE_APPLIED)
            .map(|index| LinePatch {
                operation: PatchOperation::SetKey,
                match_text: None,
                line: None,
                key: Some(format!("Key{index}")),
                value: Some(format!("overlay{index}")),
                section: Some("SECTION".to_string()),
            })
            .collect();
        let started = std::time::Instant::now();
        let outcome = apply_line_patches(&base, &patches);
        let elapsed = started.elapsed();
        assert_eq!(outcome.applied, KEY_COUNT / SAMPLE_APPLIED);
        assert!(outcome.unmatched.is_empty());
        assert_eq!(outcome.text.lines().count(), base.lines().count());
        assert!(outcome.text.contains("Key0=overlay0"));
        assert!(outcome.text.contains("Key1=base1"));
        assert!(
            elapsed < TIME_LIMIT,
            "a large preset mix took {elapsed:?}; the indexed path is not being used"
        );
    }

    fn patch_document(
        operation: PatchOperation,
        match_text: Option<&str>,
        line: Option<&str>,
    ) -> LinePatch
    {
        return LinePatch {
            operation,
            match_text: match_text.map(str::to_string),
            line: line.map(str::to_string),
            key: None,
            value: None,
            section: None,
        };
    }

    fn key_patch(
        operation: PatchOperation,
        key: &str,
        value: Option<&str>,
        section: Option<&str>,
    ) -> LinePatch
    {
        return LinePatch {
            operation,
            match_text: None,
            line: None,
            key: Some(key.to_string()),
            value: value.map(str::to_string),
            section: section.map(str::to_string),
        };
    }
}
