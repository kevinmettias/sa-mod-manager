//! Substring-matched line edits: replace-line, remove-line and insert-after.

/// Replace every line containing `needle`; returns how many changed.
pub(super) fn replace_matching_lines(lines: &mut [String], needle: &str, replacement: &str) -> usize
{
    let mut changed = 0usize;
    for line in lines
    {
        if line.contains(needle)
        {
            *line = replacement.to_string();
            changed = changed.saturating_add(1);
        }
    }
    return changed;
}

/// Remove every line containing `needle`, recording a miss or the hit count.
pub(super) fn remove_matching_lines(
    lines: &mut Vec<String>,
    needle: &str,
    unmatched: &mut Vec<String>,
    applied: &mut usize,
)
{
    let before = lines.len();
    lines.retain(|line| !line.contains(needle));
    let removed = before.saturating_sub(lines.len());
    if removed == 0
    {
        unmatched.push(needle.to_string());
    }
    *applied = applied.saturating_add(removed);
}

/// Insert `replacement` after every line containing `needle`.
pub(super) fn insert_after_matching_lines(lines: &mut Vec<String>, needle: &str, replacement: &str) -> usize
{
    let mut inserted_count = 0usize;
    let mut inserted = Vec::with_capacity(lines.len());
    for line in std::mem::take(lines)
    {
        let matches = line.contains(needle);
        inserted.push(line);
        if matches
        {
            inserted.push(replacement.to_string());
            inserted_count = inserted_count.saturating_add(1);
        }
    }
    *lines = inserted;
    return inserted_count;
}
