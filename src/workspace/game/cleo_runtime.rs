//! Package-driven CLEO layout resolution and the package-plugin facade for
//! CLEO runtime detection, inventory and health findings.

use super::{Path, PathBuf};
use crate::model::RuntimeCapability;
use std::collections::BTreeMap;
use std::fmt;

/// Package- and placement-resolved CLEO paths and runtime metadata.
#[derive(Clone, Debug, serde::Serialize)]
pub(crate) struct CleoLayout
{
    pub(crate) game_root: PathBuf,
    pub(crate) folder: PathBuf,
    pub(crate) plugins: PathBuf,
    pub(crate) modules: PathBuf,
    pub(crate) text: Option<PathBuf>,
    pub(crate) saves: Option<PathBuf>,
    pub(crate) config_file: Option<PathBuf>,
    pub(crate) opcode_database: Option<PathBuf>,
    pub(crate) log: Option<PathBuf>,
    pub(crate) asi_names: Vec<String>,
    pub(crate) cleo5_markers: Vec<String>,
    pub(crate) cleo5_plugin_prefix: Option<String>,
    pub(crate) cleo5_plugin_extension: Option<String>,
    pub(crate) blacklisted_plugins: Vec<String>,
    pub(crate) bundled_plugins: Vec<String>,
    pub(crate) script_extensions: Vec<String>,
    pub(crate) config_highlights: BTreeMap<String, String>,
    pub(crate) script_version_labels: BTreeMap<String, String>,
    pub(crate) script_version_default: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CleoRuntime
{
    Absent,
    Present,
    Cleo4,
    Cleo5,
}

impl fmt::Display for CleoRuntime
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            CleoRuntime::Absent => formatter.write_str("not installed"),
            CleoRuntime::Present => formatter.write_str("installed (version unknown)"),
            CleoRuntime::Cleo4 => formatter.write_str("CLEO 4"),
            CleoRuntime::Cleo5 => formatter.write_str("CLEO 5"),
        };
    }
}

pub(crate) fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

fn optional_slash_path(path: Option<&Path>) -> Option<String>
{
    return path.map(slash_path);
}

fn layout_payload(layout: &CleoLayout) -> serde_json::Value
{
    return serde_json::json!({
        "game_root": slash_path(&layout.game_root),
        "folder": slash_path(&layout.folder),
        "plugins": slash_path(&layout.plugins),
        "modules": slash_path(&layout.modules),
        "text": optional_slash_path(layout.text.as_deref()),
        "saves": optional_slash_path(layout.saves.as_deref()),
        "config_file": optional_slash_path(layout.config_file.as_deref()),
        "opcode_database": optional_slash_path(layout.opcode_database.as_deref()),
        "log": optional_slash_path(layout.log.as_deref()),
        "asi_names": layout.asi_names,
        "cleo5_markers": layout.cleo5_markers,
        "cleo5_plugin_prefix": layout.cleo5_plugin_prefix,
        "cleo5_plugin_extension": layout.cleo5_plugin_extension,
        "blacklisted_plugins": layout.blacklisted_plugins,
        "bundled_plugins": layout.bundled_plugins,
        "script_extensions": layout.script_extensions,
        "config_highlights": layout.config_highlights,
        "script_version_labels": layout.script_version_labels,
        "script_version_default": layout.script_version_default,
    });
}

pub(super) fn invoke_cleo_plugin(
    install_root: &Path,
    action: &str,
    layout: Option<&CleoLayout>,
    mut extra: serde_json::Value,
) -> Result<serde_json::Value, crate::prelude::AppError>
{
    let mut payload = serde_json::Map::new();
    payload.insert(
        "action".to_string(),
        serde_json::Value::String(action.to_string()),
    );
    if let Some(layout) = layout
    {
        payload.insert("layout".to_string(), layout_payload(layout));
    }
    if let Some(entries) = extra.as_object_mut()
    {
        for (key, value) in entries
        {
            payload.insert(key.clone(), value.clone());
        }
    }
    return crate::capabilities::invoke_package_plugin(
        crate::capabilities::PluginOperation::CleoRuntime,
        &serde_json::Value::Object(payload),
        install_root,
    );
}

pub(crate) fn cleo_layout(game_root: &Path) -> Option<CleoLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtime_with(RuntimeCapability::ScriptInventory)?;
    let placement = context.placement_spec();
    let destination = |key: &str| -> Option<String> {
        return placement?
            .destinations
            .iter()
            .find(|(destination, _)| destination.as_str() == key)
            .map(|(_, folder)| folder.clone());
    };
    let folder = game_root.join(&runtime.folder);
    let (Some(plugins_folder), Some(modules_folder)) =
        (runtime.plugins_folder.as_deref(), runtime.modules_folder.as_deref())
    else
    {
        return None;
    };
    let folder_target = |key: &str, relative: Option<&str>| -> Option<PathBuf> {
        if let Some(value) = destination(key)
        {
            return Some(game_root.join(value));
        }
        return relative.map(|relative| folder.join(relative));
    };
    let plugins = destination("cleo_plugins")
        .map_or_else(|| folder.join(plugins_folder), |value| game_root.join(value));
    let modules = destination("cleo_modules")
        .map_or_else(|| folder.join(modules_folder), |value| game_root.join(value));
    let text = folder_target("cleo_text", runtime.text_folder.as_deref());
    let saves = folder_target("cleo_saves", runtime.saves_folder.as_deref());
    let config_file = runtime.config_file.as_deref().map(|file| folder.join(file));
    let opcode_database = runtime
        .opcode_database
        .as_deref()
        .map(|file| folder.join(file));
    let log = runtime.log_file.as_deref().map(|file| folder.join(file));
    let mut asi_names = vec![runtime.asi.clone()];
    let lower = runtime.asi.to_ascii_lowercase();
    if !asi_names.contains(&lower)
    {
        asi_names.push(lower);
    }
    return Some(CleoLayout {
        game_root: game_root.to_path_buf(),
        folder,
        plugins,
        modules,
        text,
        saves,
        config_file,
        opcode_database,
        log,
        asi_names,
        cleo5_markers: runtime.cleo5_markers.clone(),
        cleo5_plugin_prefix: runtime.cleo5_plugin_prefix.clone(),
        cleo5_plugin_extension: runtime.cleo5_plugin_extension.clone(),
        blacklisted_plugins: runtime.blacklisted_plugins.clone(),
        bundled_plugins: runtime.bundled_plugins.clone(),
        script_extensions: crate::constants::script_extensions(),
        config_highlights: runtime.config_highlights.clone(),
        script_version_labels: runtime.script_version_labels.clone(),
        script_version_default: runtime.script_version_default.clone(),
    });
}

pub(crate) fn detect_cleo_runtime(game_root: &Path) -> CleoRuntime
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return CleoRuntime::Absent;
    };
    let Ok(response) = invoke_cleo_plugin(
        game_root,
        "detect",
        Some(&layout),
        serde_json::Value::Null,
    )
    else
    {
        return CleoRuntime::Absent;
    };
    return match response.get("runtime").and_then(serde_json::Value::as_str)
    {
        Some("present") => CleoRuntime::Present,
        Some("cleo4") => CleoRuntime::Cleo4,
        Some("cleo5") => CleoRuntime::Cleo5,
        _ => CleoRuntime::Absent,
    };
}

pub(crate) fn is_legacy_cleo_runtime(game_root: &Path) -> bool
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return false;
    };
    let Ok(response) = invoke_cleo_plugin(
        game_root,
        "legacy",
        Some(&layout),
        serde_json::Value::Null,
    )
    else
    {
        return false;
    };
    return response
        .get("legacy")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
}
