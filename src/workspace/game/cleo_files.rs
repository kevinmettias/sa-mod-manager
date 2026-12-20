//! Finding the installed CLEO scripts and plugin modules in a game folder.

use super::{Path, PathBuf, list_matching, cleo_script_extensions, has_extension_equal_to, cleo_runtime::cleo_layout};

/// CLEO scripts live directly in the package-declared CLEO folder: `.cs`
/// (CLEO5) and the `.cs4`/`.cs3` compatibility-mode scripts, per the shared
/// extension list.
pub(super) fn collect_cleo_scripts(game_root: &Path) -> Vec<PathBuf>
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return Vec::new();
    };
    let extensions = cleo_script_extensions();
    return list_matching(&layout.folder, |path| {
        extensions
            .iter()
            .any(|ext| has_extension_equal_to(path, ext))
    })
    .unwrap_or_default();
}

/// CLEO5 plugin modules (`.cleo`) load from the package-declared plugin
/// folder. Some also sit loose in the CLEO root on older setups, so scan both.
pub(super) fn collect_cleo_plugins(game_root: &Path) -> Vec<PathBuf>
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return Vec::new();
    };
    let mut plugins = list_matching(&layout.plugins, |path| {
        has_extension_equal_to(path, "cleo")
    })
    .unwrap_or_default();
    let loose = list_matching(&layout.folder, |path| has_extension_equal_to(path, "cleo"))
        .unwrap_or_default();
    plugins.extend(loose);
    return plugins;
}

/// Lowercased file stem of a plugin path (`.../SA.Audio.cleo` → `sa.audio`).
pub(super) fn plugin_stem_lower(path: &Path) -> String
{
    return path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
}
