//! Dependency version predicates.
//!
//! Package metadata states what a dependency must satisfy: Fabric uses
//! predicates such as `>=1.2 <1.4`, `~1.2`, `^0.2.3`, `1.2.x` or `a || b`, and
//! Forge/NeoForge use Maven ranges such as `[1.20,1.21)`. This module answers
//! one question — does a provider's declared version satisfy the predicate —
//! and answers `None` when either side is a shape it does not understand, so an
//! unrecognised expression is never mistaken for a satisfied or violated one.

use std::cmp::Ordering;

/// Whether `version` satisfies the dependency predicate `requirement`.
///
/// Returns `None` when the predicate or the version cannot be compared
/// numerically (a branch name, a pre-release suffix, an unevaluated range with
/// a wildcard endpoint). Numeric components compare as numbers, so `1.10` is
/// newer than `1.9`, and a missing component is zero, so `1.2` equals `1.2.0`.
pub(crate) fn version_satisfies(requirement: &str, version: &str) -> Option<bool>
{
    let version = parse_version(version)?;
    let expression = requirement.trim();
    if expression.is_empty() || expression == "*"
    {
        return Some(true);
    }
    for alternative in expression.split("||")
    {
        if alternative_satisfied(alternative.trim(), &version)?
        {
            return Some(true);
        }
    }
    return Some(false);
}

/// One `||` alternative: a Maven range, or a whitespace-separated conjunction
/// of predicate terms.
fn alternative_satisfied(expression: &str, version: &[u64]) -> Option<bool>
{
    if expression.is_empty()
    {
        return None;
    }
    if is_maven_range(expression)
    {
        return maven_range_satisfied(expression, version);
    }
    let compact = compress_operator_spacing(expression);
    let mut satisfied = true;
    let mut compared = false;
    for term in compact.split_whitespace()
    {
        compared = true;
        if !term_satisfied(term, version)?
        {
            satisfied = false;
        }
    }
    if !compared
    {
        return None;
    }
    return Some(satisfied);
}

/// A predicate term: `>=`, `<=`, `>`, `<`, `=`, tilde, caret, wildcard or an
/// exact version.
fn term_satisfied(term: &str, version: &[u64]) -> Option<bool>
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

fn version_below(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Less);
}

fn version_above(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Greater);
}

fn version_equal(version: &[u64], bound: &str) -> Option<bool>
{
    let bound = parse_version(bound)?;
    return Some(compare_versions(version, &bound) == Ordering::Equal);
}

/// `^1.2.3` (>=1.2.3, <2.0.0), `^0.2.3` (<0.3.0), `^0.0.3` (<0.0.4): the
/// leftmost non-zero component is the one whose next value ends the range.
fn caret_satisfied(bound: &str, version: &[u64]) -> Option<bool>
{
    let lower = parse_version(bound)?;
    let index = caret_upper_index(&lower);
    let mut upper = lower.clone();
    upper.truncate(index + 1);
    upper[index] = upper[index].saturating_add(1);
    return Some(in_range(version, &lower, &upper));
}

fn caret_upper_index(lower: &[u64]) -> usize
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
    if lower.len() > 2
    {
        return 2;
    }
    return lower.len().saturating_sub(1);
}

/// `~1.2` (>=1.2, <1.3), `~1.2.3` (<1.3), `~1` (>=1, <2): bump the second
/// component when the predicate names one, otherwise the first.
fn tilde_satisfied(bound: &str, version: &[u64]) -> Option<bool>
{
    let lower = parse_version(bound)?;
    let names_minor = bound.split('.').count() >= 2;
    let mut upper = lower.clone();
    if names_minor
    {
        upper.truncate(2);
        upper[1] = upper[1].saturating_add(1);
    }
    else
    {
        upper.truncate(1);
        upper[0] = upper[0].saturating_add(1);
    }
    return Some(in_range(version, &lower, &upper));
}

/// `1.2.x` / `1.2.*` matches any version under `1.2`; anything else is an
/// exact numeric version.
fn wildcard_or_exact(term: &str, version: &[u64]) -> Option<bool>
{
    let term = term.trim();
    let term = term.strip_prefix('v').unwrap_or(term);
    let mut prefix: Vec<u64> = Vec::new();
    for part in term.split('.')
    {
        if is_wildcard(part)
        {
            return Some(prefix_matches(&prefix, version));
        }
        prefix.push(part.parse::<u64>().ok()?);
    }
    return Some(compare_versions(version, &prefix) == Ordering::Equal);
}

fn is_wildcard(part: &str) -> bool
{
    return part == "x" || part == "X" || part == "*";
}

fn prefix_matches(prefix: &[u64], version: &[u64]) -> bool
{
    if prefix.is_empty()
    {
        return true;
    }
    let mut upper = prefix.to_vec();
    let last = upper.len() - 1;
    upper[last] = upper[last].saturating_add(1);
    return in_range(version, prefix, &upper);
}

fn in_range(version: &[u64], lower: &[u64], upper: &[u64]) -> bool
{
    let below_upper = compare_versions(version, upper) == Ordering::Less;
    let at_or_above_lower = compare_versions(version, lower) != Ordering::Less;
    return below_upper && at_or_above_lower;
}

fn is_maven_range(expression: &str) -> bool
{
    let first = expression.chars().next();
    let last = expression.chars().next_back();
    let opens = matches!(first, Some('[') | Some('('));
    let closes = matches!(last, Some(']') | Some(')'));
    return opens && closes;
}

/// `[1.20,1.21)`, `(1.20,)`, `[,1.21]`, `[1.20]`. An open bracket excludes
/// its bound; an empty bound leaves that side unbounded.
fn maven_range_satisfied(range: &str, version: &[u64]) -> Option<bool>
{
    if range.len() < 2
    {
        return None;
    }
    let lower_inclusive = range.starts_with('[');
    let upper_inclusive = range.ends_with(']');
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

/// Join an operator to a bound written with a space (`>= 1.2`).
fn compress_operator_spacing(expression: &str) -> String
{
    let mut compact = expression.split_whitespace().collect::<Vec<_>>().join(" ");
    for operator in [">=", "<=", ">", "<", "^", "~", "="]
    {
        compact = compact.replace(&format!("{operator} "), operator);
    }
    return compact;
}

/// A dotted numeric version. A leading `v` is ignored; anything else that is
/// not a decimal component (a pre-release suffix, a branch name) is unknown.
fn parse_version(text: &str) -> Option<Vec<u64>>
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
fn compare_versions(left: &[u64], right: &[u64]) -> Ordering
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn numeric_components_compare_as_numbers()
    {
        assert_eq!(version_satisfies("1.2", "1.2.0"), Some(true));
        assert_eq!(version_satisfies("1.2", "1.2.1"), Some(false));
        assert_eq!(version_satisfies(">=1.9", "1.10"), Some(true));
        assert_eq!(version_satisfies("<1.10", "1.9"), Some(true));
        assert_eq!(version_satisfies("v1.2", "1.2.0"), Some(true));
    }

    #[test]
    fn fabric_conjunctions_and_alternatives()
    {
        assert_eq!(version_satisfies(">=1.2 <1.4", "1.3.5"), Some(true));
        assert_eq!(version_satisfies(">=1.2 <1.4", "1.4"), Some(false));
        assert_eq!(version_satisfies(">= 1.2 < 1.4", "1.2.9"), Some(true));
        assert_eq!(version_satisfies(">=2 || <1.0", "0.9.1"), Some(true));
        assert_eq!(version_satisfies(">=2 || <1.0", "1.0.0"), Some(false));
        assert_eq!(version_satisfies("*", "4.5.6"), Some(true));
    }

    #[test]
    fn tilde_caret_and_wildcards_bracket_their_range()
    {
        assert_eq!(version_satisfies("~1.2", "1.2.9"), Some(true));
        assert_eq!(version_satisfies("~1.2", "1.3.0"), Some(false));
        assert_eq!(version_satisfies("~1", "1.9"), Some(true));
        assert_eq!(version_satisfies("^1.2.3", "1.9.0"), Some(true));
        assert_eq!(version_satisfies("^1.2.3", "2.0.0"), Some(false));
        assert_eq!(version_satisfies("^0.2.3", "0.2.9"), Some(true));
        assert_eq!(version_satisfies("^0.2.3", "0.3.0"), Some(false));
        assert_eq!(version_satisfies("^0.0.3", "0.0.3"), Some(true));
        assert_eq!(version_satisfies("1.2.x", "1.2.7"), Some(true));
        assert_eq!(version_satisfies("1.2.x", "1.3.0"), Some(false));
        assert_eq!(version_satisfies("1.x", "1.99"), Some(true));
    }

    #[test]
    fn maven_ranges_are_inclusive_or_exclusive_at_each_end()
    {
        assert_eq!(version_satisfies("[1.20,1.21)", "1.20.5"), Some(true));
        assert_eq!(version_satisfies("[1.20,1.21)", "1.21"), Some(false));
        assert_eq!(version_satisfies("[1.20,1.21)", "1.19.9"), Some(false));
        assert_eq!(version_satisfies("(1.20,1.21]", "1.20"), Some(false));
        assert_eq!(version_satisfies("(1.20,1.21]", "1.21"), Some(true));
        assert_eq!(version_satisfies("[1.20,]", "9.9"), Some(true));
        assert_eq!(version_satisfies("[,1.21)", "1.0"), Some(true));
        assert_eq!(version_satisfies("[1.20]", "1.20.0"), Some(true));
        assert_eq!(version_satisfies("[1.20]", "1.20.1"), Some(false));
    }

    #[test]
    fn shapes_it_cannot_read_are_unknown_not_satisfied()
    {
        assert_eq!(version_satisfies("git", "1.0"), None);
        assert_eq!(version_satisfies(">=1.0", "1.2-beta"), None);
        assert_eq!(version_satisfies(">=1.0-beta", "1.2"), None);
        assert_eq!(version_satisfies("", "1.0"), Some(true));
        assert_eq!(version_satisfies("[1.20,1.21)", "unreleased"), None);
    }
}
