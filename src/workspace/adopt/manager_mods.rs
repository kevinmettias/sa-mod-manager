//! Indexes of the manager's imported mods: by the `modloader/` folder each targets and by safe id.

use super::{Path, BTreeMap, state_directory, fs, read_mod_config_json, safe_name};

pub(super) fn manager_mod_folders(game_root: &Path) -> BTreeMap<String, (String, String)>
{
    let mut folders = BTreeMap::new();
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return folders;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let config_path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&config_path) else {
            continue;
        };
        for root in &config.install_roots
        {
            let mut segments = root.target.split('/');
            let Some(loader) = segments.next() else {
                continue;
            };
            if !crate::constants::is_loader_folder_word(loader)
            {
                continue;
            }
            let Some(folder) = segments.next() else {
                continue;
            };
            if folder.is_empty() || folder.starts_with('.')
            {
                continue;
            }
            folders
                .entry(folder.to_ascii_lowercase())
                .or_insert_with(|| (config.id.clone(), root.target.clone()));
        }
    }
    return folders;
}

pub(super) fn manager_mod_ids(game_root: &Path) -> BTreeMap<String, String>
{
    let mut ids = BTreeMap::new();
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return ids;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let config_path = entry.path().join("mod.json");
        if let Ok(config) = read_mod_config_json(&config_path)
        {
            ids.insert(safe_name(&config.id), config.id);
        }
    }
    return ids;
}
