//! Ordering two release labels under a version scheme, and the update relation derived from that order.

use std::cmp::Ordering;
use serde::{Deserialize, Serialize};
use super::{parse_version, compare_versions, VersionScheme, is_date_not_year_first, compare_semver, normalize_release};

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
        VersionScheme::Manual | VersionScheme::Unknown => {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum VersionRelation
{
    Newer,
    Same,
    Older,
    Unknown,
}

pub(super) fn parse_build_id(text: &str) -> Option<u64>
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

/// `latest` relative to `current`. Unknown comparison is never an update.
pub(crate) fn version_relation(
    scheme: VersionScheme,
    current: &str,
    latest: &str,
) -> VersionRelation
{
    return match compare_release_versions(scheme, current, latest)
    {
        Some(Ordering::Less) => VersionRelation::Newer,
        Some(Ordering::Equal) => VersionRelation::Same,
        Some(Ordering::Greater) => VersionRelation::Older,
        None => VersionRelation::Unknown,
    };
}
