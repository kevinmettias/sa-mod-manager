//! Start-up warnings for an explicitly configured game root, mod root or 7-Zip path that is wrong.

use super::{log_warn, Path, game_executable_path, PathBuf};
use crate::workspace::package_problems::{PackageProblemKind, collect_package_problems};

pub(super) fn warn_if_configured_game_root_invalid(game_root: Option<&Path>)
{
    let Some(root) = game_root else {
        return;
    };
    if game_executable_path(root).is_none()
    {
        // Without its package no folder is a game, and the setting is not to blame.
        let mut problems = collect_package_problems(&[]);
        problems.retain(|problem| return problem.kind != PackageProblemKind::LaterPackage);
        if !problems.is_empty()
        {
            for problem in problems
            {
                log_warn!("{}", problem.line());
            }
            return;
        }
        log_warn!(
            "configured game root `{}` has no recognizable game executable; fix SA_MOD_MANAGER_GAME_ROOT or game_root in the config, or clear it to auto-detect",
            root.display()
        );
    }
}

/// Warn about any *explicitly* configured scan root that does not exist, so a
/// typo in `mod_roots` surfaces at startup instead of silently scanning nothing.
pub(super) fn warn_if_configured_mod_roots_missing(mod_roots: Option<&[PathBuf]>)
{
    let Some(roots) = mod_roots else {
        return;
    };
    for root in roots
    {
        if !root.exists()
        {
            log_warn!(
                "configured mod root `{}` does not exist; fix mod_roots in the config or SA_MOD_MANAGER_MOD_ROOTS",
                root.display()
            );
        }
    }
}

/// Warn about an *explicitly* configured 7-Zip path that points nowhere, so a
/// stale `--7z`/`SA_MOD_MANAGER_7Z`/config path surfaces at startup instead of
/// only at first `.7z`/`.rar` use. A bare command name (no path separator) is
/// left alone — it is resolved on `PATH` later.
pub(super) fn warn_if_configured_seven_zip_missing(seven_zip: Option<&Path>)
{
    let Some(path) = seven_zip else {
        return;
    };
    let is_bare_name = path
        .parent()
        .map(|parent| parent.as_os_str().is_empty())
        .unwrap_or(true);
    if is_bare_name
    {
        return;
    }
    if !path.is_file()
    {
        log_warn!(
            "configured 7-Zip `{}` does not exist; fix --7z, SA_MOD_MANAGER_7Z, or seven_zip in the config",
            path.display()
        );
    }
}
