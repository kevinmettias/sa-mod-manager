//! What is wrong with the content of a game's script runtime, as its plugin finds it.

use super::{Path, PathBuf, script_runtime::{script_runtime_layout, invoke_script_runtime_plugin, slash_path}};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct TextKeyConflict
{
    pub(crate) key: String,
    pub(crate) files: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct ScriptIssue
{
    pub(crate) script: String,
    pub(crate) missing_plugins: Vec<String>,
    pub(crate) capabilities: Vec<String>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct ScriptDiagnostics
{
    pub(crate) blacklisted_plugins: Vec<String>,
    pub(crate) fxt_conflicts: Vec<TextKeyConflict>,
    pub(crate) script_issues: Vec<ScriptIssue>,
}

impl ScriptDiagnostics
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.blacklisted_plugins.is_empty()
            && self.fxt_conflicts.is_empty()
            && self.script_issues.is_empty();
    }
}

/// Gather the script diagnostics of an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub(crate) fn collect_script_diagnostics(game_root: &Path) -> ScriptDiagnostics
{
    let Some(layout) = script_runtime_layout(game_root) else
    {
        return ScriptDiagnostics::default();
    };
    let Ok(response) = invoke_script_runtime_plugin(
        game_root,
        "diagnostics",
        Some(&layout),
        serde_json::Value::Null,
    ) else
    {
        return ScriptDiagnostics::default();
    };
    return response
        .get("diagnostics")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
}

/// The installed plugins the runtime refuses to load.
pub(super) fn blacklisted_plugin_paths(game_root: &Path, script_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let Some(layout) = script_runtime_layout(game_root) else
    {
        return Vec::new();
    };
    let plugins: Vec<String> = script_plugins.iter().map(|path| return slash_path(path)).collect();
    let Ok(response) = invoke_script_runtime_plugin(
        game_root,
        "blacklisted_paths",
        Some(&layout),
        serde_json::json!({ "plugins": plugins }),
    ) else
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

/// GXT keys defined by more than one `.fxt` file in the package text folder.
pub(super) fn collect_text_key_conflicts(game_root: &Path) -> Vec<TextKeyConflict>
{
    let Some(layout) = script_runtime_layout(game_root) else
    {
        return Vec::new();
    };
    let Ok(response) = invoke_script_runtime_plugin(
        game_root,
        "text_key_conflicts",
        Some(&layout),
        serde_json::Value::Null,
    ) else
    {
        return Vec::new();
    };
    return response
        .get("conflicts")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
}
