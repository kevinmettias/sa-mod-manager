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
    if let Some(ini) = crate::planning::read_modloader_ini(game_root)
    {
        let rules = crate::planning::LoaderRules::of_game(game_root);
        entries.extend(modloader_ini_ignore_entries(&rules, &ini, profile_name));
    }
    return entries;
}

/// The entries the loader itself ignores for this profile: the `IgnoreFiles`
/// of the manager's profile and of the user's active profile it inherits. A
/// mention anywhere else in the ini ignores nothing.
pub(super) fn modloader_ini_ignore_entries(
    rules: &crate::planning::LoaderRules,
    ini: &str,
    profile_name: &str,
) -> Vec<String>
{
    let Some(profiles) = rules.profiles() else
    {
        return Vec::new();
    };
    let headers = [profiles.managed_name(profile_name), profiles.active(ini)]
        .map(|profile| return format!("[{}IgnoreFiles]", profiles.section_prefix_of(&profile)));
    let mut entries: Vec<String> = Vec::new();
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']')
        {
            in_section = headers.iter().any(|header| header.eq_ignore_ascii_case(line));
            continue;
        }
        if in_section && !line.is_empty()
        {
            entries.push(line.to_string());
        }
    }
    return entries;
}
