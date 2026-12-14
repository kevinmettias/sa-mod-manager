//! Paths as reports and manifests spell them: relative to the game root or to the state folder.

use crate::prelude::Path;
use crate::prelude::state_directory;

pub(super) fn display_destination(game_root: &Path, destination: &Path) -> String
{
    return destination
        .strip_prefix(game_root)
        .unwrap_or(destination)
        .to_string_lossy()
        .replace('\\', "/");
}

pub(super) fn state_relative(game_root: &Path, path: &Path) -> String
{
    return path
        .strip_prefix(state_directory(game_root))
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");
}
