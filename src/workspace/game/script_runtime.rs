//! The script runtime of a game: the entry its package declares with
//! `script-inventory`, its folders, and which generation of it is installed.

use super::{Path, PathBuf};
use crate::capabilities::package_store::{InfrastructureRuntimeSpec, RuntimeGenerationSpec};
use crate::model::{DestinationId, RuntimeCapability};
use std::collections::BTreeMap;
use std::fmt;

/// The runtime's folders in one game, placed by the package's destinations, and
/// what else the package says about it.
#[derive(Clone, Debug)]
pub(crate) struct ScriptRuntimeLayout
{
    /// What the package calls the runtime.
    pub(crate) name: String,
    pub(crate) kind: String,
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
    pub(crate) generations: Vec<GenerationLayout>,
    pub(crate) plugin_extension: Option<String>,
    pub(crate) blacklisted_plugins: Vec<String>,
    pub(crate) bundled_plugins: Vec<String>,
    pub(crate) script_extensions: Vec<String>,
    pub(crate) config_highlights: BTreeMap<String, String>,
    pub(crate) script_version_labels: BTreeMap<String, String>,
    pub(crate) script_version_default: Option<String>,
}

/// One declared generation, with the folder of this game it loads plugins from.
#[derive(Clone, Debug)]
pub(crate) struct GenerationLayout
{
    pub(crate) declared: RuntimeGenerationSpec,
    pub(crate) plugins: PathBuf,
}

/// Which script runtime a game has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ScriptRuntimeState
{
    Absent,
    /// Installed, but nothing says which generation it is.
    Present,
    Generation
    {
        id: String,
        label: String,
    },
}

impl ScriptRuntimeState
{
    /// The id a diagnose plugin reads.
    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            ScriptRuntimeState::Absent => "absent",
            ScriptRuntimeState::Present => "present",
            ScriptRuntimeState::Generation { id, .. } => id,
        };
    }
}

impl fmt::Display for ScriptRuntimeState
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            ScriptRuntimeState::Absent => formatter.write_str("not installed"),
            ScriptRuntimeState::Present => formatter.write_str("installed (version unknown)"),
            ScriptRuntimeState::Generation { label, .. } => formatter.write_str(label),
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

/// The layout as the runtime's plugin reads it. A generation's proof is keyed
/// by its id, so that a plugin finds the generations it knows by name.
fn layout_payload(layout: &ScriptRuntimeLayout) -> serde_json::Value
{
    let mut payload = serde_json::json!({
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
        "blacklisted_plugins": layout.blacklisted_plugins,
        "bundled_plugins": layout.bundled_plugins,
        "script_extensions": layout.script_extensions,
        "config_highlights": layout.config_highlights,
        "script_version_labels": layout.script_version_labels,
        "script_version_default": layout.script_version_default,
    });
    if let Some(fields) = payload.as_object_mut()
    {
        for GenerationLayout { declared, .. } in &layout.generations
        {
            let prefix = declared.bundled_plugin_prefix.as_deref();
            let extension = prefix.and(layout.plugin_extension.as_deref());
            fields.insert(format!("{}_markers", declared.id), serde_json::json!(declared.markers));
            fields.insert(format!("{}_plugin_prefix", declared.id), serde_json::json!(prefix));
            fields.insert(format!("{}_plugin_extension", declared.id), serde_json::json!(extension));
        }
    }
    return payload;
}

pub(super) fn invoke_script_runtime_plugin(
    install_root: &Path,
    action: &str,
    layout: Option<&ScriptRuntimeLayout>,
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

/// The script runtime of the game at `game_root`. `None` when its package
/// declares none.
pub(crate) fn script_runtime_layout(game_root: &Path) -> Option<ScriptRuntimeLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtime_with(RuntimeCapability::ScriptInventory)?;
    let placement = context.placement_spec();
    let placed = |id: Option<&DestinationId>| -> Option<PathBuf> {
        return placement?.destinations.get(id?).map(|folder| return game_root.join(folder));
    };
    let folder = game_root.join(&runtime.folder);
    let folder_of = |id: Option<&DestinationId>, own: Option<&str>| -> Option<PathBuf> {
        return placed(id).or_else(|| return own.map(|own| return folder.join(own)));
    };
    let InfrastructureRuntimeSpec { destinations, .. } = runtime;
    let plugins = folder_of(destinations.plugins.as_ref(), runtime.plugins_folder.as_deref())?;
    let modules = folder_of(destinations.modules.as_ref(), runtime.modules_folder.as_deref())?;
    let generations = runtime
        .generations
        .iter()
        .map(|declared| {
            return GenerationLayout {
                declared: declared.clone(),
                plugins: placed(declared.plugins_destination.as_ref()).unwrap_or_else(|| return plugins.clone()),
            };
        })
        .collect();
    let in_folder = |file: Option<&str>| return file.map(|file| return folder.join(file));
    let mut asi_names = vec![runtime.asi.clone()];
    let lower = runtime.asi.to_ascii_lowercase();
    if !asi_names.contains(&lower)
    {
        asi_names.push(lower);
    }
    return Some(ScriptRuntimeLayout {
        name: runtime.name.clone(),
        kind: runtime.kind.id().to_string(),
        game_root: game_root.to_path_buf(),
        plugins,
        modules,
        text: folder_of(destinations.text.as_ref(), runtime.text_folder.as_deref()),
        saves: folder_of(destinations.saves.as_ref(), runtime.saves_folder.as_deref()),
        config_file: in_folder(runtime.config_file.as_deref()),
        opcode_database: in_folder(runtime.opcode_database.as_deref()),
        log: in_folder(runtime.log_file.as_deref()),
        asi_names,
        generations,
        plugin_extension: runtime.plugin_extension.clone(),
        blacklisted_plugins: runtime.blacklisted_plugins.clone(),
        bundled_plugins: runtime.bundled_plugins.clone(),
        script_extensions: crate::constants::script_extensions(),
        config_highlights: runtime.config_highlights.clone(),
        script_version_labels: runtime.script_version_labels.clone(),
        script_version_default: runtime.script_version_default.clone(),
        folder,
    });
}

/// Which script runtime the game at `game_root` has.
pub(crate) fn detect_script_runtime(game_root: &Path) -> ScriptRuntimeState
{
    let Some(layout) = script_runtime_layout(game_root) else
    {
        return ScriptRuntimeState::Absent;
    };
    return detect_in(&layout);
}

fn detect_in(layout: &ScriptRuntimeLayout) -> ScriptRuntimeState
{
    let answer = invoke_script_runtime_plugin(&layout.game_root, "detect", Some(layout), serde_json::Value::Null);
    let Ok(response) = answer else
    {
        return ScriptRuntimeState::Absent;
    };
    let Some(id) = response.get("runtime").and_then(serde_json::Value::as_str) else
    {
        return ScriptRuntimeState::Absent;
    };
    let declared = layout.generations.iter().map(|generation| return &generation.declared).find(|known| return known.id == id);
    return match declared
    {
        Some(generation) => ScriptRuntimeState::Generation {
            id: generation.id.clone(),
            label: generation.label.clone(),
        },
        None if id == ScriptRuntimeState::Absent.id() => ScriptRuntimeState::Absent,
        // Installed, by the plugin's word, though the package has no name for it.
        None => ScriptRuntimeState::Present,
    };
}

/// Where the installed runtime loads plugins from, when that is not the plugin
/// folder the package places them in. An install that proves no generation is
/// taken for the `legacy` one when its plugin says so.
pub(crate) fn installed_plugin_folder(layout: &ScriptRuntimeLayout) -> Option<PathBuf>
{
    let installed = match detect_in(layout)
    {
        ScriptRuntimeState::Absent => None,
        ScriptRuntimeState::Present => legacy_generation(layout).filter(|_| return is_taken_for_legacy(layout)),
        ScriptRuntimeState::Generation { id, .. } =>
        {
            layout.generations.iter().find(|generation| return generation.declared.id == id)
        }
    };
    return installed
        .map(|generation| return generation.plugins.clone())
        .filter(|folder| return *folder != layout.plugins);
}

/// The generation the package assumes when nothing proves another.
pub(crate) fn legacy_generation(layout: &ScriptRuntimeLayout) -> Option<&GenerationLayout>
{
    return layout.generations.iter().find(|generation| return generation.declared.legacy);
}

fn is_taken_for_legacy(layout: &ScriptRuntimeLayout) -> bool
{
    return invoke_script_runtime_plugin(&layout.game_root, "legacy", Some(layout), serde_json::Value::Null)
        .ok()
        .and_then(|response| return response.get("legacy").and_then(serde_json::Value::as_bool))
        .unwrap_or(false);
}
