//! Bootstrap components GTA V needs.

use super::{Path, BootstrapReport, BootstrapCheck, check_file, CheckSpec, check_dir};

pub(super) fn collect_gta_v_bootstrap(game_root: &Path) -> BootstrapReport
{
    let mut checks = Vec::new();
    let executables: Vec<&str> = ["GTA5.exe", "GTA5_Enhanced.exe"]
        .into_iter()
        .filter(|name| game_root.join(name).is_file())
        .collect();
    checks.push(BootstrapCheck {
        id: "exe".to_string(),
        label: "GTA V executable".to_string(),
        path: "GTA5.exe | GTA5_Enhanced.exe".to_string(),
        required: true,
        present: !executables.is_empty(),
        ok: !executables.is_empty(),
        detail: if executables.is_empty()
        {
            "missing".to_string()
        }
        else
        {
            format!("{} present", executables.join(", "))
        },
    });
    check_file(game_root, CheckSpec {
            id: "asi-loader",
            label: "dinput8.dll ASI loader",
            relative: "dinput8.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "asi-loader-version",
            label: "version.dll ASI loader",
            relative: "version.dll",
            required: false,
        }, &mut checks);
    check_file(game_root, CheckSpec {
            id: "scripthookv",
            label: "ScriptHookV",
            relative: "ScriptHookV.dll",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "update",
            label: "Update overlay",
            relative: "update",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "x64",
            label: "GTA V x64 data",
            relative: "x64",
            required: true,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "scripts",
            label: "Scripts folder",
            relative: "scripts",
            required: false,
        }, &mut checks);
    check_dir(game_root, CheckSpec {
            id: "mods",
            label: "OpenIV mods folder",
            relative: "mods",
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
