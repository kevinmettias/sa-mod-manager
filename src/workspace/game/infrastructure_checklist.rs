//! The runtime checklist `inspect-game` prints: the executable and loader artefacts each game needs, and the version of the executable.

use super::{Path, game_executable_path, detect_script_runtime, inspect_infrastructure, script_runtime_layout};
use crate::capabilities::package_store::InfrastructureRuntimeSpec;
use crate::workspace::infrastructure::InfrastructureItem;

/// One line per runtime-layer item, for a game whose package declares them.
pub(super) fn print_infrastructure_items(items: &[InfrastructureItem])
{
    for item in items
    {
        println!(
            "{:28} {}",
            item.label,
            if item.present { "present" } else { "missing" }
        );
    }
}

pub(super) fn print_game_infrastructure(
    game_root: &Path,
    context: &crate::game::GameContext,
)
{
    let executable = game_executable_path(game_root)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "missing".to_string());
    println!("{:28} {}", "Game executable", executable);
    for check in crate::workspace::bootstrap::collect_bootstrap_report(game_root).checks
    {
        println!(
            "{:28} {}",
            check.label,
            if check.present { "present" } else { "missing" }
        );
    }
    // The bootstrap rules above cover the runtimes the package checks itself.
    let runtimes: Vec<InfrastructureItem> = inspect_infrastructure(game_root)
        .into_iter()
        .filter(|item| item.runtime_kind.is_some())
        .collect();
    print_infrastructure_items(&runtimes);
    if let Some(layout) = script_runtime_layout(game_root)
    {
        println!("{:28} {}", format!("{} runtime", layout.kind), detect_script_runtime(game_root));
    }
    print_game_version(game_root, context);
}

/// Report the executable's version, and warn for each runtime whose package
/// says which builds it loads in when this is not one of them.
pub(super) fn print_game_version(
    game_root: &Path,
    context: &crate::game::GameContext,
)
{
    use super::super::game_version::detect_game_version;
    if context
        .plugin_for_operation(crate::capabilities::PluginOperation::DetectGameVersion)
        .is_none()
    {
        return;
    }
    let exe = context
        .bootstrap_executable_names()
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.exists());
    let Some(exe) = exe else
    {
        return;
    };
    let version = detect_game_version(game_root, &exe);
    println!("{:28} {version}", "game version");
    if version.is_supported()
    {
        return;
    }
    let runtimes = context.infrastructure_spec().into_iter().flat_map(|spec| return &spec.runtimes);
    for note in runtimes.filter_map(unsupported_version_note)
    {
        println!("  NOTE: {note}");
    }
}

/// What to tell about a runtime on an executable its game's package does not
/// call supported. The check reads the file on disk: a build may genuinely be
/// the wrong one, but a packed executable can also read as unrecognized here
/// and still unwrap to a supported build when it runs, so this is a strong
/// hint and not a verdict.
pub(super) fn unsupported_version_note(runtime: &InfrastructureRuntimeSpec) -> Option<String>
{
    let builds = runtime.supported_game_versions.as_deref()?;
    let name = &runtime.name;
    return Some(format!(
        "{name}'s signature check does not match this exe on disk — likely the wrong \
         version ({name} needs {builds}), or a packed/Steam exe whose \
         on-disk bytes differ from runtime. {name} may refuse to load."
    ));
}
