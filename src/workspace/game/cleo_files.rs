//! Finding the installed CLEO scripts and plugin modules in a game folder.

use super::{Path, PathBuf, cleo_runtime::cleo_layout};
pub(super) use sa_mod_manager_cleo_runtime::plugin_stem_lower;

/// CLEO scripts live directly in the package-declared CLEO folder.
pub(super) fn collect_cleo_scripts(game_root: &Path) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::collect_cleo_scripts(layout.as_ref());
}

/// CLEO5 plugin modules load from the package-declared plugin folder, with
/// loose modules in the CLEO root also scanned.
pub(super) fn collect_cleo_plugins(game_root: &Path) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::collect_cleo_plugins(layout.as_ref());
}
