//! Dotted numeric versions: parsing and component-wise comparison with missing components read as zero.

use std::cmp::Ordering;

/// A dotted numeric version. A leading `v` is ignored; anything else that is
/// not a decimal component (a pre-release suffix, a branch name) is unknown.
pub(super) fn parse_version(text: &str) -> Option<Vec<u64>>
{
    let text = text.trim();
    let text = text.strip_prefix('v').unwrap_or(text);
    if text.is_empty()
    {
        return None;
    }
    let mut parts = Vec::new();
    for part in text.split('.')
    {
        let digits = part.parse::<u64>().ok()?;
        parts.push(digits);
    }
    return Some(parts);
}

/// Numeric comparison with missing components read as zero.
pub(super) fn compare_versions(left: &[u64], right: &[u64]) -> Ordering
{
    let length = left.len().max(right.len());
    for index in 0..length
    {
        let left_part = left.get(index).copied().unwrap_or(0);
        let right_part = right.get(index).copied().unwrap_or(0);
        match left_part.cmp(&right_part)
        {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    return Ordering::Equal;
}
