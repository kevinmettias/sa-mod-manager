//! The inventory of a game's scripts, as the plugin of its script runtime reads it.

use super::script_runtime::{ScriptRuntimeLayout, script_runtime_layout, invoke_script_runtime_plugin, slash_path};
use super::{AppError, Path};
use std::collections::BTreeSet;

/// A valid SRTTR header followed by two payload bytes.
pub(crate) const SAMPLE_SRTTR_FILE: [u8; 7] = [0xFF, 0x7F, 0xFE, 0x00, 0x00, 0x01, 0x02];

/// For each packaged bundled plugin, whether a matching module is installed.
/// Keyed on the lowercased file stem.
pub(crate) fn bundled_plugin_status<'a>(
    installed_stems: &BTreeSet<String>,
    bundled: &'a [String],
) -> Vec<(&'a str, bool)>
{
    return bundled
        .iter()
        .map(|name| {
            (
                name.as_str(),
                installed_stems.contains(&name.to_ascii_lowercase()),
            )
        })
        .collect();
}

/// The runtime label the package declares for a script's extension.
pub(crate) fn script_version_label<'a>(
    path: &Path,
    layout: Option<&'a ScriptRuntimeLayout>,
) -> Option<&'a str>
{
    let layout = layout?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)?;
    if let Some(label) = layout.script_version_labels.get(extension.as_str())
    {
        return Some(label.as_str());
    }
    return layout.script_version_default.as_deref();
}

fn file_check(path: &Path, action: &str) -> bool
{
    let root = crate::reporting::containing_directory(path);
    let payload = serde_json::json!({
        "root": slash_path(root),
        "path": slash_path(path),
    });
    return invoke_script_runtime_plugin(root, action, None, payload)
        .ok()
        .and_then(|response| response.get("result").and_then(serde_json::Value::as_bool))
        .unwrap_or(false);
}

pub(crate) fn is_script_module(path: &Path) -> bool
{
    // domain-vocabulary: allow: the plugin operation's action name
    return file_check(path, "is_cleo_module");
}

pub(crate) fn is_pe_image(path: &Path) -> bool
{
    return file_check(path, "is_pe_image");
}

pub(super) fn print_game_script_inventory(game_root: &Path) -> Result<(), AppError>
{
    let layout = script_runtime_layout(game_root);
    let response = invoke_script_runtime_plugin(
        game_root,
        "script_inventory",
        layout.as_ref(),
        serde_json::Value::Null,
    )?;
    if let Some(text) = response.get("text").and_then(serde_json::Value::as_str)
    {
        print!("{text}");
    }
    return Ok(());
}
