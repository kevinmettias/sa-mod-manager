//! The runtime checklist `inspect-game` prints: the executable and loader artefacts each game needs, and the GTA SA executable version.

use super::{Path, GameAdapterId, game_executable_path, detect_cleo_runtime};

pub(super) fn print_game_infrastructure(game_root: &Path, adapter: Option<GameAdapterId>)
{
    match adapter
    {
        Some(adapter) if adapter != GameAdapterId::GtaSa =>
        {
            print_adapter_infrastructure(game_root, adapter);
        }
        _ => print_sa_infrastructure(game_root),
    }
}

/// Another adapter's runtime: the executable it actually launches plus the
/// entries its own bootstrap strategy names. The SA Mod Loader/CLEO checklist
/// would otherwise report a healthy GTA IV install as entirely missing.
pub(super) fn print_adapter_infrastructure(game_root: &Path, adapter: GameAdapterId)
{
    let executable = game_executable_path(game_root)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "missing".to_string());
    println!("{:28} {}", "Game executable", executable);
    for check in adapter.runtime_checks()
    {
        let present = game_root.join(check.relative).exists();
        println!(
            "{:28} {}",
            check.label,
            if present { "present" } else { "missing" }
        );
    }
}

/// The SA checklist: Mod Loader/CLEO artefacts and the executable version.
pub(super) fn print_sa_infrastructure(game_root: &Path)
{
    for item in crate::workspace::inspect_infrastructure(game_root)
    {
        println!(
            "{:28} {}",
            item.label,
            if item.present { "present" } else { "missing" }
        );
    }
    println!("{:28} {}", "cleo runtime", detect_cleo_runtime(game_root));
    print_game_version(game_root);
}

/// Report the executable version CLEO would detect, and warn if it is one CLEO
/// cannot load. CLEO5 supports US 1.0, EU 1.0/1.01 and Steam.
pub(super) fn print_game_version(game_root: &Path)
{
    use super::super::game_version::detect_game_version;
    let exe = ["gta_sa.exe", "gta-sa.exe"]
        .into_iter()
        .map(|name| game_root.join(name))
        .find(|path| path.exists());
    let Some(exe) = exe else {
        return;
    };
    let version = detect_game_version(&exe);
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
