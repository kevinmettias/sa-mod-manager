//! `doctor`: health checks and the SA safe fixes.

use crate::prelude::{acquire_run_lock, AppError, apply_safe_doctor_fixes, collect_doctor_report, Path, PathBuf, read_active_profile, RunLock};
use super::{GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, default_game_root_path};

pub(super) fn handle_doctor_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut strict = false;
    let mut show_suppressed = false;
    let mut fix = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--strict" => strict = true,
            "--show-suppressed" => show_suppressed = true,
            "--fix" => fix = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if fix
    {
        // The safe fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let context = crate::game::GameContext::resolve(&game_root);
        let sa_install = context.has_modloader_runtime();
        if !sa_install
        {
            println!("no SA-specific safe fixes apply to this install");
        }
        else
        {
            let run_lock = acquire_run_lock(&game_root)?;
            apply_sa_safe_fixes(&game_root, &run_lock)?;
        }
    }
    let report = collect_doctor_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize doctor report: {err}")))?;
        println!("{text}");
    }
    else
    {
        report.print_text(show_suppressed);
    }
    std::process::exit(report.exit_code(strict));
}

/// Apply the SA-specific safe fixes while the run lock is held.
pub(super) fn apply_sa_safe_fixes(game_root: &Path, run_lock: &RunLock) -> Result<(), AppError>
{
    let profile = read_active_profile(game_root);
    let fixes = apply_safe_doctor_fixes(game_root, &profile, run_lock)?;
    if let Some(journal) = &fixes.prune_journal
    {
        let loader_label = crate::model::ContentCategory::viewer_label(
            crate::model::ContentViewerKind::LoaderFolders,
            "Loader",
        );
        println!("fixed: pruned stale {loader_label} profiles (journal {})", journal.display());
    }
    if fixes.fixed.is_empty() && fixes.removed_profiles.is_empty()
    {
        println!("no safe doctor fixes were needed");
    }
    for line in fixes.fixed
    {
        println!("fixed: {line}");
    }
    return Ok(());
}
