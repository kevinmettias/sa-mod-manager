//! The version scheme a release follows: inferred from two labels' shape or read from a declared name.

use super::{normalize_release, compare_semver, parse_version, is_date_not_year_first, MIN_CALENDAR_YEAR, CALVER_COMPONENTS};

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

pub(crate) fn infer_version_scheme(left: &str, right: &str) -> VersionScheme
{
    let left = normalize_release(left);
    let right = normalize_release(right);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if (left.contains('-') || right.contains('-')) && compare_semver(left, right).is_some()
    {
        return VersionScheme::Semver;
    }
    if let (Some(left_parts), Some(right_parts)) = (parse_version(left), parse_version(right))
    {
        // A date written day or month first orders by its year, then by parts
        // the label does not name; read as numbers it put September after
        // October. It is never guessed.
        if is_date_not_year_first(&left_parts) || is_date_not_year_first(&right_parts)
        {
            return VersionScheme::Unknown;
        }
        let calendar = left_parts.first().copied().unwrap_or(0) >= MIN_CALENDAR_YEAR
            && right_parts.first().copied().unwrap_or(0) >= MIN_CALENDAR_YEAR
            && left_parts.len() >= CALVER_COMPONENTS
            && right_parts.len() >= CALVER_COMPONENTS;
        return if calendar
        {
            VersionScheme::Calver
        }
        else
        {
            VersionScheme::Numeric
        };
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if is_single_build_number(left) && is_single_build_number(right)
    {
        return VersionScheme::BuildId;
    }
    return VersionScheme::Unknown;
}

/// Whether a label carries one number only (`Build 1234`, `r56`). A build
/// id compares every digit as one number, so a label with several numbers
/// (`1.2.1b`, `release-1.9.5`, `1.2.3+20240101`) would be glued into a
/// value its parts never meant: such a pair is left unknown, never guessed.
pub(super) fn is_single_build_number(text: &str) -> bool
{
    let runs = normalize_release(text)
        .split(|character: char| !character.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .count();
    return runs == 1;
}

pub(crate) fn version_scheme_from_label(label: &str) -> VersionScheme
{
    return match label.trim().to_ascii_lowercase().as_str()
    {
        "numeric" | "number" => VersionScheme::Numeric,
        "semver" => VersionScheme::Semver,
        "calver" | "calendar" | "date" => VersionScheme::Calver,
        "build" | "build-id" | "buildid" => VersionScheme::BuildId,
        _ => VersionScheme::Unknown,
    };
}
