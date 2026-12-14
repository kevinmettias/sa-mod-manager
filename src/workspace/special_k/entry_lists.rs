//! Reading Special K's blacklist/whitelist entry files and matching their entries against a normalized game root.

use crate::prelude::Path;
use std::fs;

pub(super) fn read_entry_list(path: &Path) -> Vec<String>
{
    let Ok(text) = fs::read_to_string(path) else
    {
        return Vec::new();
    };
    return text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(';') && !line.starts_with('#'))
        .map(str::to_string)
        .collect();
}

pub(super) fn matching_entries(entries: &[String], normalized_root: &str) -> Vec<String>
{
    return entries
        .iter()
        .filter(|entry| normalized_root.contains(&normalize_entry(entry)))
        .cloned()
        .collect();
}

/// Normalize an SK blacklist/whitelist entry: SK writes escaped backslashes in
/// some files, and matching is against a case-folded, slash-normalized path.
pub(super) fn normalize_entry(entry: &str) -> String
{
    let unescaped = entry.replace("\\\\", "\\");
    return normalize_path_text(&unescaped);
}

pub(super) fn normalize_path_text(value: &str) -> String
{
    return value.replace('\\', "/").to_ascii_lowercase();
}
