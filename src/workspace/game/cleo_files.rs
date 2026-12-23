//! Finding the installed CLEO scripts and plugin modules in a game folder
//! through the package-declared `cleo_runtime` plugin operation.

use super::{Path, PathBuf, cleo_runtime::{cleo_layout, invoke_cleo_plugin}};

pub(super) fn plugin_stem_lower(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
}

fn plugin_paths(game_root: &Path, action: &str) -> Vec<PathBuf>
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return Vec::new();
    };
    let Ok(response) = invoke_cleo_plugin(
        game_root,
        action,
        Some(&layout),
        serde_json::Value::Null,
    )
    else
    {
        return Vec::new();
    };
    return response
        .get("paths")
        .and_then(serde_json::Value::as_array)
        .map(|paths| {
            paths
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
}

/// CLEO scripts live directly in the package-declared CLEO folder.
pub(super) fn collect_cleo_scripts(game_root: &Path) -> Vec<PathBuf>
{
    return plugin_paths(game_root, "scripts");
}

/// CLEO5 plugin modules load from the package-declared plugin folder, with
/// loose modules in the CLEO root also scanned.
pub(super) fn collect_cleo_plugins(game_root: &Path) -> Vec<PathBuf>
{
    return plugin_paths(game_root, "plugins");
}
