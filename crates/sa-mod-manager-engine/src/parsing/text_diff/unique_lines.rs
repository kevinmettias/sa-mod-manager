//! Scans a document for the lines the other document does not carry, with their line numbers and sections.

use super::{CommentPolicy, LineAt, pair_key_counts, BTreeSet, section_header_name, line_identity, pair_key};

pub(super) fn is_ignorable_line(line: &str, comments: CommentPolicy) -> bool
{
    let line = line.trim();
    if line.is_empty()
    {
        return true;
    }
    return comments.is_skipping()
        && (line.starts_with('#') || line.starts_with(';') || line.starts_with("//"));
}

pub(super) fn unique_lines(left: &str, right: &str, comments: CommentPolicy) -> Vec<LineAt>
{
    let right_lines = sectioned_identities(right, comments);
    let left_key_counts = pair_key_counts(left);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut unique = Vec::new();
    let mut section: Option<String> = None;
    for (index, line) in left.lines().enumerate()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
        }
        if is_ignorable_line(trimmed, comments)
        {
            continue;
        }
        let identity = line_identity(section.as_deref(), trimmed, comments);
        if right_lines.contains(&identity) || !seen.insert(identity)
        {
            continue;
        }
        let pair = pair_key(section.as_deref(), trimmed);
        unique.push(LineAt {
            line: index.saturating_add(1),
            text: trimmed.to_string(),
            section: section.clone(),
            ambiguous_key: left_key_counts.get(&pair).copied().unwrap_or(0) > 1,
        });
    }
    return unique;
}

/// The identities of every non-ignorable line, keyed with its section when the
/// comparison is a config one. A settings file may legally repeat a key under
/// different sections; those lines are different settings, not the same one.
pub(super) fn sectioned_identities(text: &str, comments: CommentPolicy) -> BTreeSet<String>
{
    let mut identities = BTreeSet::new();
    let mut section: Option<String> = None;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if let Some(name) = section_header_name(trimmed)
        {
            section = Some(name.to_string());
        }
        if is_ignorable_line(trimmed, comments)
        {
            continue;
        }
        let line_identity_value = line_identity(section.as_deref(), trimmed, comments);
        identities.insert(line_identity_value);
    }
    return identities;
}
