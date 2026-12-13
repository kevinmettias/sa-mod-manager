use std::cmp::Ordering;

/// A `major.minor` version has two components; a Maven range has two brackets.
const MAJOR_MINOR_COMPONENTS: usize = 2;
const RANGE_BRACKETS_BYTES: usize = 2;
/// Prerelease ranks: higher is newer, a release outranks every suffix.
const RANK_DEV: u64 = 0;
const RANK_ALPHA: u64 = 1;
const RANK_BETA: u64 = 2;
const RANK_PRE: u64 = 3;
const RANK_RELEASE: u64 = 4;
/// A calendar version starts at this year and names three components.
const MIN_CALENDAR_YEAR: u64 = 2000;
const CALVER_COMPONENTS: usize = 3;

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
    return Some(is_in_range(version, &lower, &upper));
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
    if lower.len() > MAJOR_MINOR_COMPONENTS
    {
        return MAJOR_MINOR_COMPONENTS;
    }
    return lower.len().saturating_sub(1);
}

/// `~1.2` (>=1.2, <1.3), `~1.2.3` (<1.3), `~1` (>=1, <2): bump the second
/// component when the predicate names one, otherwise the first.
fn tilde_satisfied(bound: &str, version: &[u64]) -> Option<bool>
{
    let lower = parse_version(bound)?;
    let names_minor = bound.split('.').count() >= MAJOR_MINOR_COMPONENTS;
    let mut upper = lower.clone();
    if names_minor
    {
        upper.truncate(MAJOR_MINOR_COMPONENTS);
        upper[1] = upper[1].saturating_add(1);
    }
    else
    {
        upper.truncate(1);
        upper[0] = upper[0].saturating_add(1);
    }
    return Some(is_in_range(version, &lower, &upper));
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
            return Some(is_prefix_match(&prefix, version));
        }
        prefix.push(part.parse::<u64>().ok()?);
    }
    return Some(compare_versions(version, &prefix) == Ordering::Equal);
}

fn is_wildcard(part: &str) -> bool
{
    return part == "x" || part == "X" || part == "*";
}

fn is_prefix_match(prefix: &[u64], version: &[u64]) -> bool
{
    if prefix.is_empty()
    {
        return true;
    }
    let mut upper = prefix.to_vec();
    let last = upper.len() - 1;
    upper[last] = upper[last].saturating_add(1);
    return is_in_range(version, prefix, &upper);
}

pub(crate) fn compare_versions_text(left: &str, right: &str) -> Option<Ordering>
{
    let left = parse_version(normalize_release(left))?;
    let right = parse_version(normalize_release(right))?;
    return Some(compare_versions(&left, &right));
}

/// Compare two release labels under a declared scheme. `None` means the pair
/// cannot be ordered, so no update badge may be derived from it.
pub(crate) fn compare_release_versions(
    scheme: VersionScheme,
    left: &str,
    right: &str,
) -> Option<Ordering>
{
    return match scheme
    {
        VersionScheme::Numeric => compare_versions_text(left, right),
        // A calendar version orders year first; one written with its year
        // last names its day and month in an order the label does not say.
        VersionScheme::Calver => {
            let year_last = [left, right].into_iter().any(|label| {
                parse_version(normalize_release(label)).is_some_and(|parts| is_date_not_year_first(&parts))
            });
            if year_last
            {
                None
            }
            else
            {
                compare_versions_text(left, right)
            }
        }
        VersionScheme::Semver => compare_semver(left, right),
        VersionScheme::BuildId => Some(parse_build_id(left)?.cmp(&parse_build_id(right)?)),
        VersionScheme::Unknown => {
            if normalize_release(left).eq_ignore_ascii_case(normalize_release(right))
            {
                Some(Ordering::Equal)
            }
            else
            {
                None
            }
        }
    };
}

fn compare_semver(left: &str, right: &str) -> Option<Ordering>
{
    let left_parts = split_main_prerelease(normalize_release(left));
    let right_parts = split_main_prerelease(normalize_release(right));
    let left_main = parse_version(left_parts.main)?;
    let right_main = parse_version(right_parts.main)?;
    let main = compare_versions(&left_main, &right_main);
    if main != Ordering::Equal
    {
        return Some(main);
    }
    return Some(
        prerelease_key(left_parts.prerelease)?.cmp(&prerelease_key(right_parts.prerelease)?),
    );
}

/// How a release version is compared. `Unknown` never claims one release is
/// newer than another; the caller must ask the user or fall back to a page's
/// publish date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VersionScheme
{
    Numeric,
    Semver,
    Calver,
    BuildId,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum VersionRelation
{
    Newer,
    Same,
    Older,
    Unknown,
}

/// The version and pre-release of a semver label. Build metadata (`+...`)
/// never affects the order and may itself hold a hyphen, so it is dropped
/// before the pre-release is split off.
fn split_main_prerelease(text: &str) -> MainAndPrerelease<'_>
{
    let text = text.split_once('+').map(|(release, _build)| release).unwrap_or(text);
    if let Some((main, prerelease)) = text.split_once('-')
    {
        return MainAndPrerelease { main, prerelease: Some(prerelease) };
    }
    return MainAndPrerelease { main: text, prerelease: None };
}

/// How a pre-release orders: its stage (known words rank below a release),
/// then the numbers after the word, so `beta` < `beta.1` < `beta.2` and
/// `rc1` < `rc2`. A suffix that is not a known word and numbers is unknown
/// rather than silently older, newer or the same.
fn prerelease_key(prerelease: Option<&str>) -> Option<(u64, Vec<u64>)>
{
    let Some(prerelease) = prerelease else {
        return Some((RANK_RELEASE, Vec::new()));
    };
    let lower = prerelease.to_ascii_lowercase();
    let numbers = |text: &str| -> Option<Vec<u64>> {
        let text = text.trim_start_matches(['.', '-', '_']);
        if text.is_empty()
        {
            return Some(Vec::new());
        }
        return text
            .split('.')
            .map(|part| part.parse::<u64>().ok())
            .collect();
    };
    // Longer words first, so `preview` is not read as `pre` + `view`.
    for (word, rank) in [
        ("preview", RANK_PRE),
        ("alpha", RANK_ALPHA),
        ("beta", RANK_BETA),
        ("dev", RANK_DEV),
        ("pre", RANK_PRE),
        ("rc", RANK_PRE),
    ]
    {
        if let Some(rest) = lower.strip_prefix(word)
        {
            return Some((rank, numbers(rest)?));
        }
    }
    if lower
        .chars()
        .all(|character| character.is_ascii_digit() || character == '.')
    {
        return Some((0, numbers(&lower)?));
    }
    return None;
}

struct MainAndPrerelease<'a>
{
    main: &'a str,
    prerelease: Option<&'a str>,
}

fn parse_build_id(text: &str) -> Option<u64>
{
    let digits: String = normalize_release(text)
        .chars()
        .filter(|character| character.is_ascii_digit())
        .collect();
    if digits.is_empty()
    {
        return None;
    }
    return digits.parse::<u64>().ok();
}

fn is_in_range(version: &[u64], lower: &[u64], upper: &[u64]) -> bool
{
    let below_upper = compare_versions(version, upper) == Ordering::Less;
    let at_or_above_lower = compare_versions(version, lower) != Ordering::Less;
    return below_upper && at_or_above_lower;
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

/// Normalize a release label: trim, drop a leading `v`, and strip range
/// brackets so `[1.2.3]` compares like `1.2.3`.
fn normalize_release(text: &str) -> &str
{
    let trimmed = text.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    return trimmed
        .trim_matches(|character| matches!(character, '[' | ']' | '(' | ')'))
        .trim();
}
