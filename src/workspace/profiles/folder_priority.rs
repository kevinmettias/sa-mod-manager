//! `ModLoader` per-folder priority pins for a profile and whether a pin reaches a folder.

use super::{Path, AppError, state_directory, read_modloader_overrides, write_modloader_overrides, load_profile_for_edit, BTreeSet, read_mod_config_json, fs};

/// Set or clear one ModLoader per-folder priority override for a profile.
pub(crate) fn set_profile_folder_priority(
    game_root: &Path,
    profile_name: &str,
    folder: &str,
    priority: Option<i32>,
) -> Result<PinReach, AppError>
{
    let reach = match priority
    {
        Some(priority) => pin_reach(game_root, profile_name, folder, priority)?,
        None => PinReach::Applies,
    };
    let state = state_directory(game_root);
    let mut overrides = read_modloader_overrides(&state, profile_name);
    super::super::modloader_priority::set_folder_priority(&mut overrides, folder, priority);
    write_modloader_overrides(&state, profile_name, &overrides)?;
    return Ok(reach);
}

/// Whether a ModLoader priority pin reaches a folder today.
#[derive(Debug, PartialEq)]
pub(crate) enum PinReach
{
    Applies,
    /// No folder of the profile's mods has the name: the pin is kept for one
    /// added later, and these are the folders it could name now.
    NoFolder(Vec<String>),
}

/// A pin reaches only a folder one of the profile's mods provides, enabled or
/// not; hiding one (`0` or below) also reaches a folder already in
/// `modloader/`. A folder typed wrong was stored and silently never applied.
pub(super) fn pin_reach(game_root: &Path, profile_name: &str, folder: &str, priority: i32) -> Result<PinReach, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let loader_folders = crate::planning::LoaderFolders::of_game(game_root);
    let mut folders: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        if let Ok(config) = read_mod_config_json(&entry.config)
        {
            let provided = crate::planning::modloader_folders_of(&config, &entry.root_overrides, &loader_folders);
            folders.extend(provided);
        }
    }
    if priority <= 0
        && let Some(layout) = crate::workspace::modloader_layout(game_root)
        && let Ok(entries) = fs::read_dir(layout.folder)
    {
        for entry in entries.flatten().filter(|entry| entry.path().is_dir())
        {
            folders.insert(entry.file_name().to_string_lossy().to_string());
        }
    }
    if folders.iter().any(|known| known.eq_ignore_ascii_case(folder))
    {
        return Ok(PinReach::Applies);
    }
    return Ok(PinReach::NoFolder(folders.into_iter().collect()));
}
