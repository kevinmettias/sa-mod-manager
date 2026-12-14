//! The `IgnoreFiles` entries `ModLoader` applies to a profile.

use super::{Path, state_directory, read_profile_json};

pub(super) fn has_profile_file_ignore(game_root: &Path, profile_name: &str, file: &str) -> bool
{
    let entries = profile_ignore_entries(game_root, profile_name);
    return crate::planning::should_skip_file(&entries, Path::new(file));
}

/// Every `IgnoreFiles` entry ModLoader applies to the profile, matched the way
/// ModLoader matches them (globs against the name or mod-relative path): the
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
    let ini = crate::planning::read_modloader_ini(game_root).unwrap_or_default();
    let ini_entries = modloader_ini_ignore_entries(&ini, profile_name);
    entries.extend(ini_entries);
    return entries;
}

/// The entries ModLoader itself ignores for this profile: the `IgnoreFiles`
/// of the manager's profile and of the user's active profile it inherits. A
/// mention anywhere else in the ini ignores nothing.
pub(super) fn modloader_ini_ignore_entries(ini: &str, profile_name: &str) -> Vec<String>
{
    let headers = [
        crate::planning::modloader_managed_profile_name(profile_name),
        crate::planning::modloader_active_profile(ini),
    ]
    .map(|profile| format!("[Profiles.{profile}.IgnoreFiles]"));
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
