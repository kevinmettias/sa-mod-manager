//! Applying a patch list to BOM-free text: route each operation to its handler and keep the file's line endings.

use super::{LinePatch, PatchOutcome, has_all_set_key_patches, inferred_separator, apply_set_key_patches, PatchOperation, replace_matching_lines, remove_matching_lines, insert_after_matching_lines, try_apply_set_key, remove_key_lines, patch_label};

pub(super) fn apply_line_patches_to_unmarked_text(text: &str, patches: &[LinePatch]) -> PatchOutcome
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
                applied = applied.saturating_add(hit);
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
                applied = applied.saturating_add(hit);
            }
            PatchOperation::AppendLine => {
                lines.push(patch.line.clone().unwrap_or_default());
                applied = applied.saturating_add(1);
            }
            PatchOperation::SetKey => {
                try_apply_set_key(&mut lines, patch, default_separator);
                applied = applied.saturating_add(1);
            }
            // Done before, on the bytes of the file.
            PatchOperation::ReplaceBytes => {}
            PatchOperation::RemoveKey => {
                let removed = remove_key_lines(&mut lines, patch);
                if removed == 0
                {
                    unmatched.push(patch_label(patch));
                }
                applied = applied.saturating_add(removed);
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
