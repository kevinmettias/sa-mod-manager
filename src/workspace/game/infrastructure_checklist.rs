//! The runtime checklist `inspect-game` prints: the executable and loader artefacts each game needs, and the GTA SA executable version.

use super::{Path, game_executable_path, detect_cleo_runtime, inspect_infrastructure};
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
    if context.has_modloader_runtime()
    {
        println!("{:28} {}", "cleo runtime", detect_cleo_runtime(game_root));
        print_game_version(game_root, context);
    }
}

/// Report the executable version CLEO would detect, and warn if it is one CLEO
/// cannot load. CLEO5 supports US 1.0, EU 1.0/1.01 and Steam.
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
    if !version.is_cleo_supported()
    {
        // The check reads the exe on disk. A modern Steam/retail build genuinely
        // needs a downgrade for CLEO; but a Steam-DRM-packed exe can also read as
        // unrecognized here while still unwrapping to a supported build at
        // runtime — so this is a strong hint, not a verdict.
        println!(
            "  NOTE: CLEO's signature check does not match this exe on disk — likely the wrong \
             version (CLEO needs 1.0, EU, or the older Steam build), or a packed/Steam exe whose \
             on-disk bytes differ from runtime. CLEO may refuse to load."
        );
    }
}
