use crate::prelude::*;

/// One line-level edit a profile applies after materialization. Operations are
/// deliberately format-agnostic: they match a line by substring and replace,
/// remove, insert after it, or append a line. Game-specific understanding of
/// the line lives in the rule the user writes, not in the manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchOperation
{
    ReplaceLine,
    RemoveLine,
    InsertAfter,
    AppendLine,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LinePatch
{
    pub(crate) operation: PatchOperation,
    pub(crate) match_text: Option<String>,
    pub(crate) line: Option<String>,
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
    let match_text = object
        .get("match")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let line = object
        .get("line")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let operation = match operation
    {
        "replace-line" => PatchOperation::ReplaceLine,
        "remove-line" => PatchOperation::RemoveLine,
        "insert-after" => PatchOperation::InsertAfter,
        "append-line" => PatchOperation::AppendLine,
        other => {
            return Err(format!(
                "unknown op `{other}`; expected replace-line, remove-line, insert-after or append-line"
            ));
        }
    };
    let needs_match = operation != PatchOperation::AppendLine;
    let needs_line = operation != PatchOperation::RemoveLine;
    if needs_match
        && match_text
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .is_empty()
    {
        return Err(format!("{} needs a non-empty `match`", operation_name(operation)));
    }
    if needs_line && line.is_none()
    {
        return Err(format!("{} needs a `line`", operation_name(operation)));
    }
    return Ok(LinePatch {
        operation,
        match_text,
        line,
    });
}

fn operation_name(operation: PatchOperation) -> &'static str
{
    return match operation
    {
        PatchOperation::ReplaceLine => "replace-line",
        PatchOperation::RemoveLine => "remove-line",
        PatchOperation::InsertAfter => "insert-after",
        PatchOperation::AppendLine => "append-line",
    };
}

/// Apply line operations in order. A `replace-line`/`remove-line`/`insert-after`
/// applies to every matching line; an unmatched match is reported instead of
/// failing the run, so a patch survives a mod update that moved a line.
pub(crate) fn apply_line_patches(text: &str, patches: &[LinePatch]) -> PatchOutcome
{
    let ended_with_newline = text.ends_with('\n');
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let mut applied = 0usize;
    let mut unmatched = Vec::new();
    for patch in patches
    {
        let needle = patch.match_text.as_deref().unwrap_or_default();
        match patch.operation
        {
            PatchOperation::ReplaceLine => {
                let mut hit = false;
                for line in &mut lines
                {
                    if line.contains(needle)
                    {
                        *line = patch.line.clone().unwrap_or_default();
                        hit = true;
                        applied += 1;
                    }
                }
                if !hit
                {
                    unmatched.push(needle.to_string());
                }
            }
            PatchOperation::RemoveLine => {
                let before = lines.len();
                lines.retain(|line| !line.contains(needle));
                let removed = before - lines.len();
                if removed == 0
                {
                    unmatched.push(needle.to_string());
                }
                applied += removed;
            }
            PatchOperation::InsertAfter => {
                let mut hit = false;
                let mut inserted = Vec::with_capacity(lines.len());
                for line in std::mem::take(&mut lines)
                {
                    let matches = line.contains(needle);
                    inserted.push(line);
                    if matches
                    {
                        inserted.push(patch.line.clone().unwrap_or_default());
                        hit = true;
                        applied += 1;
                    }
                }
                lines = inserted;
                if !hit
                {
                    unmatched.push(needle.to_string());
                }
            }
            PatchOperation::AppendLine => {
                lines.push(patch.line.clone().unwrap_or_default());
                applied += 1;
            }
        }
    }
    let mut result = lines.join("\n");
    if ended_with_newline && !result.is_empty()
    {
        result.push('\n');
    }
    return PatchOutcome {
        text: result,
        applied,
        unmatched,
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn patch(
        operation: PatchOperation,
        match_text: Option<&str>,
        line: Option<&str>,
    ) -> LinePatch
    {
        return LinePatch {
            operation,
            match_text: match_text.map(str::to_string),
            line: line.map(str::to_string),
        };
    }

    #[test]
    fn replace_remove_insert_and_append_apply_in_order()
    {
        let text = "APC 1\nBUFFALO 2\nPOLICE 3\n";
        let outcome = apply_line_patches(
            &text,
            &[
                patch(PatchOperation::ReplaceLine, Some("APC"), Some("APC 9")),
                patch(PatchOperation::RemoveLine, Some("BUFFALO"), None),
                patch(PatchOperation::InsertAfter, Some("POLICE"), Some("TAXI 4")),
                patch(PatchOperation::AppendLine, None, Some("END")),
            ],
        );
        assert_eq!(outcome.applied, 4);
        assert!(outcome.unmatched.is_empty());
        assert_eq!(outcome.text, "APC 9\nPOLICE 3\nTAXI 4\nEND\n");
    }

    #[test]
    fn unmatched_lines_are_reported_not_fatal()
    {
        let outcome = apply_line_patches(
            "one\ntwo\n",
            &[patch(PatchOperation::ReplaceLine, Some("absent"), Some("x"))],
        );
        assert_eq!(outcome.applied, 0);
        assert_eq!(outcome.unmatched, vec!["absent".to_string()]);
        assert_eq!(outcome.text, "one\ntwo\n");
    }

    #[test]
    fn patches_parse_from_profile_extra_and_reject_bad_operations()
    {
        let extra: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"common/data/handling.dat":[{"op":"replace-line","match":"APC","line":"APC 9"}]}}"#,
        )
        .expect("parse extra");
        let patches = parse_profile_patches(&extra).expect("valid patches");
        assert_eq!(patches["common/data/handling.dat"].len(), 1);

        let bad: BTreeMap<String, serde_json::Value> = serde_json::from_str(
            r#"{"patches":{"x":[{"op":"explode"}]}}"#,
        )
        .expect("parse extra");
        assert!(parse_profile_patches(&bad).is_err());
    }
}
