//! Where the manager's mods and permanent installs put their files, so a
//! doctor can tell the folders nothing accounts for.

use super::Path;
use crate::prelude::{
    BTreeMap, BTreeSet, fs, read_active_profile, read_mod_config_json, read_profile_json,
    state_directory, unescape_value,
};
use serde_json::{Value, json};

/// Every imported mod with the game-relative targets of its install roots, as
/// the active profile overrides them.
pub(super) fn collect(game_root: &Path) -> Vec<Value>
{
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("mods")) else
    {
        return Vec::new();
    };
    let profile_overrides = active_profile_root_overrides(game_root);
    let mut mods = Vec::new();
    for entry in entries.filter_map(|entry| return entry.ok())
    {
        let Ok(config) = read_mod_config_json(&entry.path().join("mod.json")) else
        {
            continue;
        };
        let overrides = profile_overrides.get(&config.id.to_ascii_lowercase());
        let targets: Vec<String> = config
            .install_roots
            .iter()
            .map(|root| {
                return overrides
                    .and_then(|overrides| return overrides.get(&root.source))
                    .unwrap_or(&root.target)
                    .clone();
            })
            .collect();
        mods.push(json!({ "id": config.id, "name": config.name, "targets": targets }));
    }
    return mods;
}

/// The active profile's enabled root-target overrides, keyed by lowercase mod
/// id and then by install-root source.
fn active_profile_root_overrides(game_root: &Path) -> BTreeMap<String, BTreeMap<String, String>>
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else
    {
        return BTreeMap::new();
    };
    let mut overrides: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for entry in profile.mods.iter().filter(|entry| return entry.enabled)
    {
        let targets: BTreeMap<String, String> = entry
            .root_overrides
            .iter()
            .filter_map(|(source, root_override)| {
                let target = root_override.target.clone()?;
                return Some((source.clone(), target));
            })
            .collect();
        if !targets.is_empty()
        {
            overrides.insert(entry.id.to_ascii_lowercase(), targets);
        }
    }
    return overrides;
}

/// Subfolders of a runtime's mod folder (lowercased) that a permanent install
/// still in place wrote. Such an install keeps no mod config, but its journal
/// records every file it wrote, and uninstalling it takes them out again: the
/// manager accounts for the folder.
pub(super) fn installed_folders(game_root: &Path, runtime_folder: &Path) -> BTreeSet<String>
{
    let state = state_directory(game_root);
    let prefix = format!(
        "{}/",
        runtime_folder.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    );
    let mut folders = BTreeSet::new();
    for txid in crate::workspace::gc::permanent_installs_still_applied(game_root, &state)
    {
        let journal = state.join("journals").join(format!("{txid}.journal"));
        let Ok(text) = fs::read_to_string(&journal) else
        {
            continue;
        };
        for line in text.lines()
        {
            let Some(record) =
                line.strip_prefix("new=").or_else(|| return line.strip_prefix("backup="))
            else
            {
                continue;
            };
            let destination = unescape_value(record.split('|').next().unwrap_or_default())
                .replace('\\', "/")
                .to_lowercase();
            if let Some((folder, _)) =
                destination.strip_prefix(&prefix).and_then(|rest| return rest.split_once('/'))
            {
                folders.insert(folder.to_string());
            }
        }
    }
    return folders;
}
