//! The `IgnoreFiles` entries the loader applies to a profile.

use super::{Path, state_directory, read_profile_json};

pub(super) fn has_profile_file_ignore(game_root: &Path, profile_name: &str, file: &str) -> bool
{
    let entries = profile_ignore_entries(game_root, profile_name);
    return crate::planning::should_skip_file(&entries, Path::new(file));
}

/// Every `IgnoreFiles` entry the loader applies to the profile, matched the way
/// the loader matches them (globs against the name or mod-relative path): the
/// profile's own list, which a run writes into the ini, and the ini's entries.
pub(super) fn profile_ignore_entries(game_root: &Path, profile_name: &str) -> Vec<String>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut entries: Vec<String> = read_profile_json(&profile_path)
        .ok()
        .and_then(|profile| profile.extra.get("ignore_files").cloned())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect();
    if let Some(ini) = crate::planning::read_folder_loader_config(game_root)
    {
        let rules = crate::planning::LoaderRules::of_game(game_root);
        entries.extend(loader_config_ignore_entries(&rules, &ini, profile_name));
    }
    return entries;
}

/// The entries the loader itself ignores for this profile: the `IgnoreFiles`
/// of the manager's profile and of the user's active profile it inherits. A
/// mention anywhere else in the ini ignores nothing.
pub(super) fn loader_config_ignore_entries(
    rules: &crate::planning::LoaderRules,
    ini: &str,
    profile_name: &str,
) -> Vec<String>
{
    let Some(profiles) = rules.profiles() else
    {
        return Vec::new();
    };
    return [profiles.managed_name(profile_name), profiles.active(ini)]
        .iter()
        .flat_map(|profile| {
            return profiles.load_rules(ini, profile, crate::planning::RulesOf::Parent, &[]).ignore_files;
        })
        .collect();
}
