//! Folders under `modloader` in the game that no manager mod or permanent
//! install accounts for: state and profile data resolve here, findings come
//! from the extracted game-doctor crate.

use super::{
    BTreeSet, Path, Finding, fs, state_directory, read_mod_config_json,
    read_active_profile, BTreeMap, read_profile_json, unescape_value,
};

/// ModLoader folders present in the game but not referenced by any manager mod.
pub(super) fn collect_unmanaged_modloader_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let Some(modloader) = crate::workspace::modloader_layout(runtime_root).map(|layout| layout.folder) else
    {
        return;
    };
    let profile_overrides = active_profile_root_overrides(game_root);
    let mut mods = Vec::new();
    if let Ok(entries) = fs::read_dir(state_directory(game_root).join("mods"))
    {
        for entry in entries.filter_map(|entry| entry.ok())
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
                    overrides
                        .and_then(|overrides| overrides.get(&root.source))
                        .cloned()
                        .unwrap_or_else(|| root.target.clone())
                })
                .collect();
            mods.push(serde_json::json!({
                "id": config.id,
                "name": config.name,
                "targets": targets,
            }));
        }
    }
    let installed = installed_modloader_folders(game_root, &modloader);
    let installed: Vec<String> = installed.into_iter().collect();
    let active_profile = read_active_profile(game_root);
    let root = super::plugin_root(&[game_root, &modloader]);
    findings.extend(super::doctor_findings(
        "unmanaged_modloader", // domain-vocabulary: allow: game-doctors plugin action id
        &root,
        serde_json::json!({
            "root": super::slash_path(&root),
            "modloader_folder": super::slash_path(&modloader), // domain-vocabulary: allow: game-doctors plugin payload key
            "mods": mods,
            "installed_folders": installed,
            "active_profile": active_profile,
        }),
    ));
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
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let targets: BTreeMap<String, String> = entry
            .root_overrides
            .iter()
            .filter_map(|(source, root_override)| {
                root_override
                    .target
                    .clone()
                    .map(|target| (source.clone(), target))
            })
            .collect();
        if !targets.is_empty()
        {
            overrides.insert(entry.id.to_ascii_lowercase(), targets);
        }
    }
    return overrides;
}

/// ModLoader folders (lowercased) a permanent install still in place wrote.
/// Such an install keeps no mod config, but its journal records every file it
/// wrote, and uninstalling it removes them: the manager manages the folder.
fn installed_modloader_folders(game_root: &Path, modloader: &Path) -> BTreeSet<String>
{
    let state = state_directory(game_root);
    let prefix = format!(
        "{}/",
        modloader.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
    );
    let mut folders = BTreeSet::new();
    for txid in super::super::gc::permanent_installs_still_applied(game_root, &state)
    {
        let journal = state.join("journals").join(format!("{txid}.journal"));
        let Ok(text) = fs::read_to_string(&journal) else
        {
            continue;
        };
        for line in text.lines()
        {
            let Some(record) = line.strip_prefix("new=").or_else(|| line.strip_prefix("backup=")) else
            {
                continue;
            };
            let destination = unescape_value(record.split('|').next().unwrap_or_default())
                .replace('\\', "/")
                .to_lowercase();
            if let Some((folder, _)) = destination.strip_prefix(&prefix).and_then(|rest| rest.split_once('/'))
            {
                folders.insert(folder.to_string());
            }
        }
    }
    return folders;
}
