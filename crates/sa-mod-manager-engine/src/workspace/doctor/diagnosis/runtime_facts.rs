//! Facts about the runtimes a package declares. Every runtime gets its place
//! and presence; what more the host reads follows from the capabilities the
//! package lists for it.

use super::super::{RunContent, slash_path};
use super::{Path, mod_targets};
use crate::capabilities::package_store::{InfrastructureRuntimeSpec, InfrastructureSpec};
use crate::game::GameContext;
use crate::model::RuntimeCapability;
use crate::planning::LoaderRules;
use crate::prelude::{
    MAX_CONTROL_FILE_BYTES, read_active_profile, read_folder_loader_log, read_text_any_encoding_capped,
};
use crate::workspace::infrastructure::runtime_library_folders;
use crate::workspace::{
    ScriptRuntimeState, collect_script_diagnostics, detect_script_runtime, folder_loader_layout,
};
use serde_json::{Map, Value, json};

pub(super) fn collect(game_root: &Path, inspected_root: &Path, inspected: &GameContext, run: &RunContent) -> Vec<Value>
{
    let Some(spec) = inspected.infrastructure_spec() else
    {
        return Vec::new();
    };
    return spec
        .runtimes
        .iter()
        .map(|runtime| return runtime_fact(game_root, inspected_root, spec, runtime, run))
        .collect();
}

fn runtime_fact(
    game_root: &Path,
    inspected_root: &Path,
    spec: &InfrastructureSpec,
    runtime: &InfrastructureRuntimeSpec,
    run: &RunContent,
) -> Value
{
    let folder = inspected_root.join(&runtime.folder);
    let config_file = runtime.config_file.as_ref().map(|file| return slash_path(&folder.join(file)));
    let mut library_names = vec![runtime.library.clone(), runtime.library.to_ascii_lowercase()];
    library_names.dedup();
    let present = runtime_library_folders(spec)
        .iter()
        .any(|searched| {
            let library = Path::new(searched).join(&runtime.library);
            return inspected_root.join(&library).is_file() || run.brings(&slash_path(&library));
        });
    let capabilities: Vec<&str> =
        runtime.capabilities.iter().map(|capability| return capability.id()).collect();
    let mut fact = Map::from_iter([
        ("kind".to_string(), json!(runtime.kind.id())),
        ("name".to_string(), json!(runtime.name)),
        ("capabilities".to_string(), json!(capabilities)),
        ("present".to_string(), json!(present)),
        ("folder".to_string(), json!(slash_path(&folder))),
        ("config_file".to_string(), json!(config_file)),
        ("library_names".to_string(), json!(library_names)),
    ]);
    for capability in &runtime.capabilities
    {
        let (name, value) = match capability
        {
            RuntimeCapability::FolderPriorities =>
            {
                ("folder_priorities", folder_priorities(game_root, inspected_root))
            }
            RuntimeCapability::ScriptInventory => ("script_inventory", script_inventory(inspected_root, present)),
        };
        fact.insert(name.to_string(), value);
    }
    return Value::Object(fact);
}

/// What the runtime's config and log say, and which of its folders and
/// profiles the manager accounts for.
fn folder_priorities(game_root: &Path, inspected_root: &Path) -> Value
{
    let Some(layout) = folder_loader_layout(inspected_root) else
    {
        return Value::Null;
    };
    let config_text = layout.config_file.as_ref().and_then(|file| {
        return read_text_any_encoding_capped(file, MAX_CONTROL_FILE_BYTES)
            .ok()
            .map(|(text, _encoding)| return text);
    });
    let log = read_folder_loader_log(inspected_root).map(|summary| {
        return json!({
            "version": summary.version,
            "errors": summary.errors,
            "warnings": summary.warnings,
            "truncated": summary.truncated,
        });
    });
    let rules = LoaderRules::of_game(game_root);
    let managed_profile = rules
        .profiles()
        .map(|profiles| return profiles.managed_name(&read_active_profile(game_root)));
    // The game folder's own config is the one `doctor --fix` cleans up.
    let stale = crate::workspace::folder_loader_cleanup::prune_stale_managed_profiles(game_root)
        .unwrap_or_default();
    return json!({
        sa_mod_manager_plugin_contract::loader::LOADER: rules.declared_facts(),
        "config_text": config_text,
        "log": log,
        "managed_profile": managed_profile,
        // A start by the manager names the managed profile to the game. An
        // environment is started in no other way; the game folder's own files
        // are, unless a run has it now.
        "started_by_manager": inspected_root != game_root || crate::planning::is_run_in_progress(game_root),
        "stale_profiles": stale.removed_profiles,
        "reset_active_profile": stale.reset_active_profile,
        "installed_folders": mod_targets::installed_folders(game_root, &layout.folder),
    });
}

/// Which script runtime is installed, and what is wrong with its content. One
/// that only a run brings has no content in the game folder to look at.
fn script_inventory(inspected_root: &Path, is_present: bool) -> Value
{
    let runtime = detect_script_runtime(inspected_root);
    if runtime == ScriptRuntimeState::Absent && is_present
    {
        return json!({ "runtime": ScriptRuntimeState::Present.id(), "diagnostics": null });
    }
    let diagnostics =
        (runtime != ScriptRuntimeState::Absent).then(|| return collect_script_diagnostics(inspected_root));
    return json!({ "runtime": runtime.id(), "diagnostics": diagnostics });
}
