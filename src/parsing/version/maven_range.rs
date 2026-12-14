//! Forge/NeoForge Maven ranges such as `[1.20,1.21)`, with inclusive or exclusive bounds.

use std::cmp::Ordering;
use super::{parse_version, compare_versions};

pub(super) const RANGE_BRACKETS_BYTES: usize = 2;

pub(super) fn is_maven_range(expression: &str) -> bool
{
    let first = expression.chars().next();
    let last = expression.chars().next_back();
    let opens = matches!(first, Some('[') | Some('('));
    let closes = matches!(last, Some(']') | Some(')'));
    return opens && closes;
}

/// `[1.20,1.21)`, `(1.20,)`, `[,1.21]`, `[1.20]`. An open bracket excludes
/// its bound; an empty bound leaves that side unbounded.
pub(super) fn maven_range_satisfied(range: &str, version: &[u64]) -> Option<bool>
{
    if range.len() < RANGE_BRACKETS_BYTES
    {
        return None;
    }
    let inner = &range[1..range.len() - 1];
    let Some((lower, upper)) = inner.split_once(',') else
    {
        let bound = parse_version(inner.trim())?;
        return Some(compare_versions(version, &bound) == Ordering::Equal);
    };
    let lower = lower.trim();
    let upper = upper.trim();
    if !lower.is_empty()
    {
        let lower_inclusive = range.starts_with('[');
        let bound = parse_version(lower)?;
        let ordering = compare_versions(version, &bound);
        let below = ordering == Ordering::Less;
        let excluded = ordering == Ordering::Equal && !lower_inclusive;
        if below || excluded
        {
            return Some(false);
        }
    }
    if !upper.is_empty()
    {
        let upper_inclusive = range.ends_with(']');
        let bound = parse_version(upper)?;
        let ordering = compare_versions(version, &bound);
        let above = ordering == Ordering::Greater;
        let excluded = ordering == Ordering::Equal && !upper_inclusive;
        if above || excluded
        {
            return Some(false);
        }
    }
    return Some(true);
}
