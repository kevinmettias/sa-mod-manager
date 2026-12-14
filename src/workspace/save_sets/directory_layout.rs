//! Where a save set's index, metadata and revision directories live under the manager state directory.

use super::{Path, PathBuf, state_directory, safe_name};

pub(crate) fn save_sets_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("save-sets");
}

pub(crate) fn save_set_directory(game_root: &Path, name: &str) -> PathBuf
{
    return save_sets_root(game_root).join(safe_name(name));
}

pub(crate) fn revision_directory(game_root: &Path, set: &str, revision: &str) -> PathBuf
{
    return save_set_directory(game_root, set)
        .join("revisions")
        .join(safe_name(revision));
}

pub(super) fn index_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("index.json");
}

pub(super) fn meta_path(game_root: &Path, name: &str) -> PathBuf
{
    return save_set_directory(game_root, name).join("set.json");
}
