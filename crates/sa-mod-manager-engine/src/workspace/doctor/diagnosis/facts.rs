//! The neutral facts a `diagnose` request carries: where the install is, what
//! its package declares about it, and what the manager knows. None of them
//! names a game.

use super::super::{MAX_LOG_TAIL_BYTES, RunContent, imported_provider_hint, slash_path};
use super::{Path, mod_targets, runtime_facts};
use crate::game::GameContext;
use crate::prelude::{MAX_CONTROL_FILE_BYTES, PathBuf, read_active_profile};
use crate::workspace::infrastructure::InfrastructureItem;
use crate::workspace::{infrastructure_provider_files, inspect_infrastructure};
use serde_json::{Map, Value, json};

/// One `diagnose` request.
pub(super) struct Request
{
    /// The folder the plugin may read; it holds every path the facts name.
    pub(super) readable_root: PathBuf,
    pub(super) payload: Value,
}

/// Gather the facts about the game at `game_root`, whose active profile runs
/// from `inspected_root`. What the run of that profile brings counts as there.
pub(super) fn collect(game_root: &Path, inspected_root: &Path, run: &RunContent) -> Request
{
    let context = GameContext::resolve(game_root);
    let inspected = GameContext::resolve(inspected_root);
    let mut infrastructure = inspect_infrastructure(inspected_root);
    for item in &mut infrastructure
    {
        item.present |= run.brings(&item.relative);
    }
    let provider_files = context
        .diagnostics_spec()
        .map(|spec| return spec.provider_files)
        .unwrap_or_default();
    let install_root = install_root(&context, game_root);
    let readable_root = common_folder(&[game_root, inspected_root, &install_root])
        .unwrap_or_else(|| return inspected_root.to_path_buf());
    let payload = json!({
        "root": slash_path(&readable_root),
        "game_root": slash_path(game_root),
        "inspected_root": slash_path(inspected_root),
        "install_root": slash_path(&install_root),
        "active_profile": read_active_profile(game_root),
        "limits": {
            "log_tail_bytes": MAX_LOG_TAIL_BYTES,
            "control_file_bytes": MAX_CONTROL_FILE_BYTES,
        },
        "variants": variants(&context),
        "runtime_logs": runtime_logs(&context),
        "adopt": adopt(&context),
        "bootstrap_executables": inspected.bootstrap_executable_names(),
        "infrastructure": infrastructure.iter().map(infrastructure_fact).collect::<Vec<Value>>(),
        "baseline": baseline(game_root),
        "dependencies": dependencies(inspected_root, run),
        "mods": mod_targets::collect(game_root),
        "hints": provider_hints(game_root, provider_files, &infrastructure),
        "runtimes": runtime_facts::collect(game_root, inspected_root, &inspected, run),
    });
    return Request { readable_root, payload };
}

/// The smallest folder holding every one of `paths`, or `None` when only a
/// whole drive does: a plugin reads one install, never everything beside it.
fn common_folder(paths: &[&Path]) -> Option<PathBuf>
{
    let (first, rest) = paths.split_first()?;
    let folder = first
        .ancestors()
        .find(|folder| return rest.iter().all(|path| return path.starts_with(folder)))?;
    return folder.parent().map(|_| return folder.to_path_buf());
}

fn install_root(context: &GameContext, game_root: &Path) -> PathBuf
{
    return context
        .install
        .as_ref()
        .map_or_else(|| return game_root.to_path_buf(), |install| return PathBuf::from(&install.root));
}

fn variant_fact(executables: &[String], episodes: &[String]) -> Value
{
    return json!({ "executables": executables, "episodes": episodes });
}

/// The executables and episodes of every launchable variant.
fn variants(context: &GameContext) -> Vec<Value>
{
    return context
        .install
        .iter()
        .flat_map(|install| return &install.variants)
        .map(|variant| return variant_fact(&variant.executables, &variant.episodes))
        .collect();
}

fn runtime_logs(context: &GameContext) -> Vec<String>
{
    return context
        .runtime_logs()
        .unwrap_or_default()
        .into_iter()
        .map(|log| return log.path)
        .collect();
}

/// Which folder names under a mods folder belong to a runtime patch.
fn adopt(context: &GameContext) -> Value
{
    let (names, prefixes) = context
        .adopt_spec()
        .map(|spec| return (spec.runtime_patch_names, spec.runtime_patch_prefixes))
        .unwrap_or_default();
    return json!({ "runtime_patch_names": names, "runtime_patch_prefixes": prefixes });
}

fn infrastructure_fact(item: &InfrastructureItem) -> Value
{
    return json!({
        "label": item.label,
        "relative": item.relative,
        "present": item.present,
        "provider_files": item.provider_files,
        "requirement": item.requirement,
        "from_settings": item.from_settings,
        "missing_severity": item.missing_severity,
        "missing_title": item.missing_title,
        "runtime_kind": item.runtime_kind,
    });
}

/// Game files that differ from the recorded baseline, when one is recorded and
/// something does.
fn baseline(game_root: &Path) -> Option<Value>
{
    let diff = crate::workspace::baseline::diff_baseline(game_root).ok()??;
    return (!diff.is_clean())
        .then(|| return json!({ "changed": diff.changed, "missing": diff.missing }));
}

fn dependencies(inspected_root: &Path, run: &RunContent) -> Vec<Value>
{
    let name_of = |place: &str| return Path::new(place).file_name().map(|name| return name.to_string_lossy().to_string());
    let is_brought = |place: &str| return run.brings(place) || name_of(place).is_some_and(|name| return run.brings_somewhere(&name));
    return crate::workspace::dependencies::collect_dependency_status_with(inspected_root, &is_brought)
        .into_iter()
        .map(|status| {
            return json!({
                "id": status.id,
                "name": status.name,
                "found": status.found,
                "optional": status.optional,
                "required_by": status.required_by,
                "has_source": status.has_source,
            });
        })
        .collect();
}

/// Which imported mods provide a runtime file, for every set of alternatives
/// the package asks about and every missing infrastructure file. The key joins
/// the set's names with `|`.
fn provider_hints(
    game_root: &Path,
    mut sets: Vec<Vec<String>>,
    infrastructure: &[InfrastructureItem],
) -> Value
{
    for item in infrastructure.iter().filter(|item| return !item.present)
    {
        let names = infrastructure_provider_files(item);
        if !sets.contains(&names)
        {
            sets.push(names);
        }
    }
    let mut hints = Map::new();
    for names in sets
    {
        let wanted: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(hint) = imported_provider_hint(game_root, &wanted)
        {
            hints.insert(names.join("|"), Value::String(hint));
        }
    }
    return Value::Object(hints);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_plugin_reads_the_install_and_never_a_whole_drive()
    {
        let repository = crate::test_support::repository_root();
        let game = repository.as_path();
        let environment = game.join("deployments").join("default").join("root");
        assert_eq!(common_folder(&[game, game, game]).as_deref(), Some(game));
        assert_eq!(common_folder(&[game, &environment, game]).as_deref(), Some(game));
        let drive = game.ancestors().last().expect("an absolute path has a drive");
        let elsewhere = drive.join("somewhere else");
        assert_eq!(common_folder(&[game, &elsewhere]), None);
    }
}
