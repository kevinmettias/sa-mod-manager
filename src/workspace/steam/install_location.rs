//! The Steam library and `common` folder a game install lives in.

use crate::prelude::{Path, PathBuf};
use std::fs;
use super::has_ignoring_case_prefix;

pub(super) struct SteamLibrary
{
    pub(super) root: PathBuf,
    pub(super) install_folder: String,
}

/// The Steam library root an install lives in.
pub(crate) fn steam_library_root_for_game(root: &Path) -> Option<PathBuf>
{
    return steam_library_for(root).map(|library| library.root);
}

/// The Steam library an install belongs to: the nearest `steamapps` ancestor
/// and the `common/<folder>` it lives under. Nested game roots (GTA IV's
/// `GTAIV` under `Grand Theft Auto IV`) still resolve to their common folder.
pub(super) fn steam_library_for(root: &Path) -> Option<SteamLibrary>
{
    let mut current = Some(root);
    while let Some(path) = current
    {
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("steamapps"))
        {
            let library_root = path.parent()?.to_path_buf();
            let common = path.join("common");
            let install_folder = common_folder_of(&common, root)?;
            return Some(SteamLibrary {
                root: library_root,
                install_folder,
            });
        }
        current = path.parent();
    }
    return None;
}

/// The name of the `common` child folder that contains the game root.
pub(super) fn common_folder_of(common: &Path, root: &Path) -> Option<String>
{
    let entries = fs::read_dir(common).ok()?;
    for entry in entries.flatten()
    {
        let path = entry.path();
        // Windows folders match whatever their case, and the root arrives
        // spelled however it was typed (Steam's registry spells it lowercase).
        if path.is_dir() && has_ignoring_case_prefix(root, &path)
        {
            return path.file_name()?.to_str().map(str::to_string);
        }
    }
    return None;
}
