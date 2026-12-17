//! Runs an earlier session left in the game folder, taken out before a launch plays over them.

use super::{AppError, Path, PathBuf, log_warn, state_directory};
use crate::planning::rollback::{RollbackOptions, is_run_journal, rollback_journal_with_options};

/// Take out the runs an earlier session left applied (the manager was closed
/// or killed before it rolled back, or its cleanup failed) before a launch
/// plays the game folder. A run prepared over them copies nothing for a file
/// they already deployed identically, so its own cleanup would leave their
/// mods in the folder; a VFS launch mounts over them. Either way the game
/// loads them. Newest first, as stacked runs must be; what the game changed
/// is kept in the trash. The caller holds the run lock, so no managed launch
/// owns them; a game running from the folder may still be playing one
/// prepared for a manual launch, so then nothing is touched and the launch
/// stops. A run that cannot be taken out stops the launch too, rather than
/// play with its mods. Returns the journals it rolled back.
pub(crate) fn recover_abandoned_runs(game_root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let abandoned = abandoned_run_journals(game_root);
    if abandoned.is_empty()
    {
        return Ok(Vec::new());
    }
    let running = crate::game_launch::running_install_programs(game_root);
    if !running.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}) and the game is running from it (process {}); close the game, then launch again",
            journal_names(&abandoned),
            running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
        )));
    }
    for journal in &abandoned
    {
        log_warn!("cleaning up a run an earlier session left applied: {}", journal.display());
        rollback_journal_with_options(journal, game_root, RollbackOptions::after_play()).map_err(|err| {
            err.context(format!(
                "an earlier run is still applied to the game folder and could not be cleaned up, so the launch was stopped rather than play with its mods; resolve the cause, then retry with `cleanup-run {}`",
                journal.display()
            ))
        })?;
    }
    return Ok(abandoned);
}

/// The journals of runs still applied, newest first. Permanent installs are
/// recorded the same way but are meant to stay, so only run journals count.
fn abandoned_run_journals(game_root: &Path) -> Vec<PathBuf>
{
    let journals = state_directory(game_root).join("journals");
    let mut abandoned: Vec<PathBuf> = crate::planning::applied_runs(game_root)
        .into_iter()
        .map(|txid| journals.join(format!("{txid}.journal")))
        .filter(|journal| is_run_journal(journal))
        .collect();
    abandoned.sort_by_key(|journal| std::cmp::Reverse(prepared_unix(journal)));
    return abandoned;
}

/// When a run was prepared: its id is `run-<profile>-<unix>`. The profile
/// leads, so the ids themselves do not sort by time across profiles.
fn prepared_unix(journal: &Path) -> u64
{
    return journal
        .file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit('-').next())
        .and_then(|stamp| stamp.parse().ok())
        .unwrap_or(0);
}

fn journal_names(journals: &[PathBuf]) -> String
{
    return journals
        .iter()
        .filter_map(|journal| journal.file_stem().map(|stem| stem.to_string_lossy().to_string()))
        .collect::<Vec<_>>()
        .join(", ");
}
