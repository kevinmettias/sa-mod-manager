//! Finding the installed CLEO scripts and plugin modules in a game folder.

use super::{Path, PathBuf, list_matching, cleo_script_extensions, has_extension_equal_to};

/// CLEO scripts live directly in `CLEO/`: `.cs` (CLEO5) and the `.cs4`/`.cs3`
/// compatibility-mode scripts, per the shared extension list.
pub(super) fn collect_cleo_scripts(game_root: &Path) -> Vec<PathBuf>
{
    let extensions = cleo_script_extensions();
    return list_matching(&game_root.join("CLEO"), |path| {
        extensions
            .iter()
            .any(|ext| has_extension_equal_to(path, ext))
    })
    .unwrap_or_default();
}

/// CLEO5 plugin modules (`.cleo`) load from `CLEO/cleo_plugins/`. Some also sit
/// loose in `CLEO/` on older setups, so scan both.
pub(super) fn collect_cleo_plugins(game_root: &Path) -> Vec<PathBuf>
{
    let cleo_dir = game_root.join("CLEO");
    let mut plugins = list_matching(&cleo_dir.join("cleo_plugins"), |path| {
        has_extension_equal_to(path, "cleo")
    })
    .unwrap_or_default();
    let loose = list_matching(&cleo_dir, |path| has_extension_equal_to(path, "cleo")).unwrap_or_default();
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
