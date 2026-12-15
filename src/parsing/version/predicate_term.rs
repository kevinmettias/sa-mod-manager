//! One Fabric predicate term: comparison operators, tilde, caret, wildcard or an exact version.

use std::cmp::Ordering;
use super::{parse_version, compare_versions};

/// A `major.minor` version has two components; a Maven range has two brackets.
pub(super) const MAJOR_MINOR_COMPONENTS: usize = 2;

/// A predicate term: `>=`, `<=`, `>`, `<`, `=`, tilde, caret, wildcard or an
/// exact version.
pub(super) fn term_satisfied(term: &str, version: &[u64]) -> Option<bool>
{
    if let Some(bound) = term.strip_prefix(">=")
    {
        return version_below(version, bound).map(|below| !below);
    }
    if let Some(bound) = term.strip_prefix("<=")
    {
        return version_above(version, bound).map(|above| !above);
    }
    if let Some(bound) = term.strip_prefix('>')
    {
        return version_above(version, bound);
    }
    if let Some(bound) = term.strip_prefix('<')
    {
        return version_below(version, bound);
    }
    if let Some(bound) = term.strip_prefix('=')
    {
        return version_equal(version, bound);
    }
    if let Some(bound) = term.strip_prefix('^')
    {
        return caret_satisfied(bound, version);
    }
    if let Some(bound) = term.strip_prefix('~')
    {
        return tilde_satisfied(bound, version);
    }
    return wildcard_or_exact(term, version);
}

pub(super) fn version_below(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Less);
}

pub(super) fn version_above(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Greater);
}

pub(super) fn version_equal(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Equal);
}

/// `^1.2.3` (>=1.2.3, <2.0.0), `^0.2.3` (<0.3.0), `^0.0.3` (<0.0.4): the
/// leftmost non-zero component is the one whose next value ends the range.
pub(super) fn caret_satisfied(bound: &str, version: &[u64]) -> Option<bool>
{
    let lower = parse_version(bound)?;
    let index = caret_upper_index(&lower);
    let upper = bump_last(lower.get(..=index)?)?;
    return Some(is_in_range(version, &lower, &upper));
}

pub(super) fn caret_upper_index(lower: &[u64]) -> usize
{
    let major_nonzero = lower.first().copied().unwrap_or(0) > 0;
    if major_nonzero
    {
        return 0;
    }
    let minor_nonzero = lower.get(1).copied().unwrap_or(0) > 0;
    if minor_nonzero
    {
        return 1;
    }
    if lower.len() > MAJOR_MINOR_COMPONENTS
    {
        return MAJOR_MINOR_COMPONENTS;
    }
    return lower.len().saturating_sub(1);
}

/// `~1.2` (>=1.2, <1.3), `~1.2.3` (<1.3), `~1` (>=1, <2): bump the second
/// component when the predicate names one, otherwise the first.
pub(super) fn tilde_satisfied(bound: &str, version: &[u64]) -> Option<bool>
{
    let lower = parse_version(bound)?;
    let names_minor = bound.split('.').count() >= MAJOR_MINOR_COMPONENTS;
    let kept = if names_minor
    {
        MAJOR_MINOR_COMPONENTS
    }
    else
    {
        1
    };
    let upper = bump_last(lower.get(..kept)?)?;
    return Some(is_in_range(version, &lower, &upper));
}

/// `1.2.x` / `1.2.*` matches any version under `1.2`; anything else is an
/// exact numeric version.
pub(super) fn wildcard_or_exact(term: &str, version: &[u64]) -> Option<bool>
{
    let term = term.trim();
    let term = term.strip_prefix('v').unwrap_or(term);
    let mut prefix: Vec<u64> = Vec::new();
    for part in term.split('.')
    {
        if is_wildcard(part)
        {
            return Some(is_prefix_match(&prefix, version));
        }
        prefix.push(part.parse::<u64>().ok()?);
    }
    return Some(compare_versions(version, &prefix) == Ordering::Equal);
}

pub(super) fn is_wildcard(part: &str) -> bool
{
    return part == "x" || part == "X" || part == "*";
}

pub(super) fn is_prefix_match(prefix: &[u64], version: &[u64]) -> bool
{
    let Some(upper) = bump_last(prefix) else {
        return true;
    };
    return is_in_range(version, prefix, &upper);
}

/// `components` with its last component raised by one: the exclusive upper
/// end of the range those components name. `None` when there are none.
pub(super) fn bump_last(components: &[u64]) -> Option<Vec<u64>>
{
    let (last, kept) = components.split_last()?;
    let mut upper = kept.to_vec();
    upper.push(last.saturating_add(1));
    return Some(upper);
}

pub(super) fn is_in_range(version: &[u64], lower: &[u64], upper: &[u64]) -> bool
{
    let below_upper = compare_versions(version, upper) == Ordering::Less;
    let at_or_above_lower = compare_versions(version, lower) != Ordering::Less;
    return below_upper && at_or_above_lower;
}
