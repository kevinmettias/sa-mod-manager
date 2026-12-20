//! Finding the installed CLEO scripts and plugin modules in a game folder.

use super::{Path, PathBuf, cleo_runtime::cleo_layout};
#[cfg(feature = "cleo-runtime")]
pub(super) use sa_mod_manager_cleo_runtime::plugin_stem_lower;

#[cfg(not(feature = "cleo-runtime"))]
pub(super) fn plugin_stem_lower(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
}

/// CLEO scripts live directly in the package-declared CLEO folder.
pub(super) fn collect_cleo_scripts(game_root: &Path) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    #[cfg(feature = "cleo-runtime")]
    {
        return sa_mod_manager_cleo_runtime::collect_cleo_scripts(layout.as_ref());
    }
    #[cfg(not(feature = "cleo-runtime"))]
    {
        let _ = layout;
        return Vec::new();
    }
}

/// CLEO5 plugin modules load from the package-declared plugin folder, with
/// loose modules in the CLEO root also scanned.
pub(super) fn collect_cleo_plugins(game_root: &Path) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    #[cfg(feature = "cleo-runtime")]
    {
        return sa_mod_manager_cleo_runtime::collect_cleo_plugins(layout.as_ref());
    }
    #[cfg(not(feature = "cleo-runtime"))]
    {
        let _ = layout;
        return Vec::new();
    }
}
