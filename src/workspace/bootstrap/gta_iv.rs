//! Bootstrap components GTA IV and its episodes need.

use super::{Path, BootstrapReport, check_file, CheckSpec, fs, BootstrapCheck, check_dir};

pub(super) fn collect_gta_iv_bootstrap(game_root: &Path) -> BootstrapReport
{
    let mut checks = Vec::new();
    check_file(game_root, CheckSpec {
            id: "gtaiv-exe",
            label: "GTAIV executable",
            relative: "GTAIV.exe",
            required: true,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "play-gtaiv",
            label: "PlayGTAIV launcher",
            relative: "PlayGTAIV.exe",
            required: false,
        }, &mut checks);
    // Complete Edition effectively requires FusionFix; a legacy install can run
    // without it, so a missing copy there is only a warning.
    let complete_edition = fs::read_to_string(game_root.join("update").join("update.txt"))
        .map(|text| text.to_ascii_lowercase().contains("complete edition"))
        .unwrap_or(false);
    check_file(game_root, CheckSpec {
            id: "fusionfix",
            label: "GTAIV.EFLC.FusionFix",
            relative: "plugins/GTAIV.EFLC.FusionFix.asi",
            required: complete_edition,
        }, &mut checks);
    let loader = ["dinput8.dll", "dsound.dll"]
        .into_iter()
        .find(|name| game_root.join(name).is_file());
    checks.push(BootstrapCheck {
        id: "asi-loader".to_string(),
        label: "ASI loader".to_string(),
        path: "dinput8.dll | dsound.dll".to_string(),
        required: false,
        present: loader.is_some(),
        ok: loader.is_some(),
        detail: loader
            .map(|name| format!("{name} present"))
            .unwrap_or_else(|| "missing".to_string()),
    });
    check_dir(game_root, CheckSpec {
            id: "common",
            label: "GTA IV common data",
            relative: "common",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "pc",
            label: "GTA IV pc data",
            relative: "pc",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "update",
            label: "Update overlay",
            relative: "update",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "tlads",
            label: "The Lost and Damned",
            relative: "TLAD",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "tbogt",
            label: "The Ballad of Gay Tony",
            relative: "TBoGT",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "dxvk-d3d9",
            label: "DXVK d3d9",
            relative: "d3d9.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "dxvk-vulkan",
            label: "DXVK vulkan",
            relative: "vulkan.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "commandline",
            label: "commandline.txt",
            relative: "commandline.txt",
            required: false,
        }, &mut checks);
    let errors = checks
        .iter()
        .filter(|check| check.required && !check.ok)
        .count();
    let warnings = checks
        .iter()
        .filter(|check| !check.required && !check.ok)
        .count();
    return BootstrapReport {
        version: 1,
        game_root: game_root.display().to_string(),
        checks,
        errors,
        warnings,
    };
}
