//! Package-plugin facade for CLEO health findings.

use super::{Path, PathBuf, cleo_runtime::{cleo_layout, invoke_cleo_plugin, slash_path}};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct TextKeyConflict
{
    pub(crate) key: String,
    pub(crate) files: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct CleoScriptIssue
{
    pub(crate) script: String,
    pub(crate) missing_plugins: Vec<String>,
    pub(crate) capabilities: Vec<String>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct CleoDiagnostics
{
    pub(crate) blacklisted_plugins: Vec<String>,
    pub(crate) fxt_conflicts: Vec<TextKeyConflict>,
    pub(crate) script_issues: Vec<CleoScriptIssue>,
}

impl CleoDiagnostics
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.blacklisted_plugins.is_empty()
            && self.fxt_conflicts.is_empty()
            && self.script_issues.is_empty();
    }
}

/// Gather the CLEO diagnostics for an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub(crate) fn collect_cleo_diagnostics(game_root: &Path) -> CleoDiagnostics
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return CleoDiagnostics::default();
    };
    let Ok(response) = invoke_cleo_plugin(
        game_root,
        "diagnostics",
        Some(&layout),
        serde_json::Value::Null,
    ) else
    {
        return CleoDiagnostics::default();
    };
    return response
        .get("diagnostics")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
}

/// The installed `.cleo` plugins CLEO5 blacklists.
pub(super) fn blacklisted_plugin_paths(game_root: &Path, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return Vec::new();
    };
    let plugins: Vec<String> = cleo_plugins.iter().map(|path| return slash_path(path)).collect();
    let Ok(response) = invoke_cleo_plugin(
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
    let Some(layout) = cleo_layout(game_root) else
    {
        return Vec::new();
    };
    let Ok(response) = invoke_cleo_plugin(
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
