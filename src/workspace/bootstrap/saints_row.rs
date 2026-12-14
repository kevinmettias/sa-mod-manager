//! Bootstrap components each Saints Row game needs.

use super::{Path, GameAdapterId, BootstrapReport, check_file, CheckSpec, check_dir, pe_large_address_aware, BootstrapCheck};

pub(super) fn collect_saints_row_bootstrap(
    game_root: &Path,
    adapter: GameAdapterId,
) -> BootstrapReport
{
    let mut checks = Vec::new();
    let exe = adapter.runtime_executable().unwrap_or("game.exe");
    check_file(game_root, CheckSpec {
            id: "exe",
            label: "Saints Row executable",
            relative: exe,
            required: true,
        }, &mut checks);
    for spec in adapter.runtime_checks()
    {
        if spec.directory
        {
            check_dir(game_root, CheckSpec {
            id: spec.id,
            label: spec.label,
            relative: spec.relative,
            required: spec.required,
        }, &mut checks);
        }
        else
        {
            check_file(game_root, CheckSpec {
            id: spec.id,
            label: spec.label,
            relative: spec.relative,
            required: spec.required,
        }, &mut checks);
        }
    }
    for exe in adapter.large_address_aware_executables()
    {
        let path = game_root.join(exe);
        if !path.is_file()
        {
            continue;
        }
        let Some(laa) = pe_large_address_aware(&path) else {
            continue;
        };
        let detail = if laa
        {
            "large-address-aware".to_string()
        }
        else
        {
            adapter.large_address_aware_missing_detail().to_string()
        };
        checks.push(BootstrapCheck {
            id: adapter.large_address_aware_id(exe),
            label: adapter.large_address_aware_label(exe),
            path: exe.to_string(),
            required: false,
            present: laa,
            ok: laa,
            detail,
        });
    }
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
