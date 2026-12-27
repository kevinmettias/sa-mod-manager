//! Fixture values, matchable mods and profile entries the load order tests build.

use super::*;

/// Fixture values: the exported load order under judgment is what these name.
pub(super) const SAMPLE_TWO: i32 = 2;

pub(super) const SAMPLE_THREE: i32 = 3;

pub(super) fn matchable_mod(values: &[&str]) -> Vec<MatchableMod>
{
    return values
        .iter()
        .map(|value| MatchableMod {
            id: value.to_string(),
            haystack: normalize_match_text(value),
            active: true,
        })
        .collect();
}

pub(super) fn export_entry(id: &str, activation: ProfileModActivation, load_order: i32) -> ProfileModEntry
{
    return ProfileModEntry {
        id: id.to_string(),
        enabled: activation.is_enabled(),
        load_order,
        config: PathBuf::from(format!("{id}.json")),
        ..Default::default()
    };
}
