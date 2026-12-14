//! The wrapper launch option that hands Steam's `%command%` to the launch shim.

use std::path::Path;

/// Compose the per-app Steam launch option. `%command%` is literal; Steam
/// expands it to its own executable and arguments before starting the shim.
pub(crate) fn compose_steam_launch_option(
    shim: &Path,
    manager: &Path,
    game_root: &Path,
    display_name: &str,
) -> String
{
    return format!(
        "\"{}\" --game \"{}\" --manager \"{}\" --name \"{}\" -- %command%",
        forward_path(shim),
        forward_path(game_root),
        forward_path(manager),
        display_name.replace('"', ""),
    );
}

pub(super) fn forward_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}
