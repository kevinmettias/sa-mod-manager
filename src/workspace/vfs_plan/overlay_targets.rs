//! Where an overlay appears in the game: a file's game-relative target and the whole-folder mount placed where a run puts the folder.

use super::{Path, VfsMount, normalize_path};

/// Compute the overlay plan for a profile independently of any provider. This
/// is the data a virtual-filesystem engine would hand to a mount API; it does
/// not mount or launch anything and does not claim isolation.
/// A run destination as the game-relative path a file overlay names.
pub(super) fn game_relative_target(destination: &Path, game_root: &Path) -> String
{
    return destination
        .strip_prefix(game_root)
        .map(|relative| relative.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
}

/// One folder to mount whole, with where the run places it.
pub(super) struct WholeFolderMount<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) load_order: i32,
    pub(super) source: &'a Path,
    pub(super) kind: &'a str,
    pub(super) declared_target: &'a str,
    pub(super) relative_target: &'a Path,
}

/// One whole-folder mount: the folder is overlaid where the run places it.
pub(super) fn whole_folder_mount(folder: WholeFolderMount<'_>) -> VfsMount
{
    let resolved_target = folder
        .relative_target
        .to_string_lossy()
        .replace('\\', "/");
    let target = if resolved_target.is_empty()
    {
        normalize_path(folder.declared_target)
    }
    else
    {
        resolved_target
    };
    return VfsMount {
        mod_id: folder.mod_id.to_string(),
        load_order: folder.load_order,
        source: folder.source.display().to_string(),
        target,
        kind: folder.kind.to_string(),
    };
}
