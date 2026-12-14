//! Semantic version ordering: the main version, then the pre-release stage and its numbers.

use std::cmp::Ordering;
use super::{normalize_release, parse_version, compare_versions};

/// Prerelease ranks: higher is newer, a release outranks every suffix.
pub(super) const RANK_DEV: u64 = 0;

pub(super) const RANK_ALPHA: u64 = 1;

pub(super) const RANK_BETA: u64 = 2;

pub(super) const RANK_PRE: u64 = 3;

pub(super) const RANK_RELEASE: u64 = 4;

pub(super) fn compare_semver(left: &str, right: &str) -> Option<Ordering>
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

/// The version and pre-release of a semver label. Build metadata (`+...`)
/// never affects the order and may itself hold a hyphen, so it is dropped
/// before the pre-release is split off.
pub(super) fn split_main_prerelease(text: &str) -> MainAndPrerelease<'_>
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
pub(super) fn prerelease_key(prerelease: Option<&str>) -> Option<(u64, Vec<u64>)>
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

pub(super) struct MainAndPrerelease<'a>
{
    pub(super) main: &'a str,
    pub(super) prerelease: Option<&'a str>,
}
