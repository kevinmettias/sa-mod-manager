//! Whether a version satisfies a dependency predicate: `||` alternatives, each a Maven range or a conjunction of terms.

use super::{parse_version, is_maven_range, maven_range_satisfied, term_satisfied};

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
pub(super) fn alternative_satisfied(expression: &str, version: &[u64]) -> Option<bool>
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

/// Join an operator to a bound written with a space (`>= 1.2`).
pub(super) fn compress_operator_spacing(expression: &str) -> String
{
    let mut compact = expression.split_whitespace().collect::<Vec<_>>().join(" ");
    for operator in [">=", "<=", ">", "<", "^", "~", "="]
    {
        compact = compact.replace(&format!("{operator} "), operator);
    }
    return compact;
}
