//! What is wrong with the content of a game's script runtime, as its plugin finds it.

use super::{Path, script_runtime::{script_runtime_layout, invoke_script_runtime_plugin}};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TextKeyConflict
{
    pub key: String,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct ScriptIssue
{
    pub script: String,
    pub missing_plugins: Vec<String>,
    pub capabilities: Vec<String>,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct ScriptDiagnostics
{
    pub blacklisted_plugins: Vec<String>,
    pub fxt_conflicts: Vec<TextKeyConflict>,
    pub script_issues: Vec<ScriptIssue>,
}

impl ScriptDiagnostics
{
    pub fn is_empty(&self) -> bool
    {
        return self.blacklisted_plugins.is_empty()
            && self.fxt_conflicts.is_empty()
            && self.script_issues.is_empty();
    }
}

/// Gather the script diagnostics of an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub fn collect_script_diagnostics(game_root: &Path) -> ScriptDiagnostics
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

