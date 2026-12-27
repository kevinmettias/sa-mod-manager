//! Finding the installed scripts and plugin modules of a game's script runtime
//! through the package-declared `cleo_runtime` plugin operation.

use super::{Path, PathBuf, script_runtime::{script_runtime_layout, invoke_script_runtime_plugin}};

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
    let Some(layout) = script_runtime_layout(game_root) else
    {
        return Vec::new();
    };
    let Ok(response) = invoke_script_runtime_plugin(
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

/// Scripts lie directly in the folder the package declares for the runtime.
pub(super) fn collect_scripts(game_root: &Path) -> Vec<PathBuf>
{
    return plugin_paths(game_root, "scripts");
}

/// Plugin modules load from the plugin folder the package declares; loose ones
/// in the runtime's own folder are scanned too.
pub(super) fn collect_script_plugins(game_root: &Path) -> Vec<PathBuf>
{
    return plugin_paths(game_root, "plugins");
}
