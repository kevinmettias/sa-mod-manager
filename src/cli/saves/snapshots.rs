//! `saves restore` and `saves history`: restoring a save snapshot and the snapshot history.

use super::{Path, ResolvedSavePolicy, AppError, usage_error, acquire_run_lock, restore_save_snapshot, ForceMode, save_history, restore_history};

/// Restore a snapshot after the confirmation and lock, then report the result.
pub(in crate::cli) struct SaveRestoreCommandOptions<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) policy: &'a ResolvedSavePolicy,
    pub(in crate::cli) positional: &'a [String],
    pub(in crate::cli) yes: bool,
    pub(in crate::cli) force: bool,
}

pub(in crate::cli) fn restore_saves_command(options: SaveRestoreCommandOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let policy = options.policy;
    let positional = options.positional;
    let yes = options.yes;
    let force = options.force;
    let selector = positional.get(1).ok_or_else(|| {
        usage_error("saves restore needs a snapshot id or directory")
    })?;
    if !yes
    {
        return Err(usage_error(
            "saves restore overwrites live saves; re-run with --yes (and --force if newer)",
        ));
    }
    let _lock = acquire_run_lock(game_root)?;
    let result = restore_save_snapshot(game_root, policy, selector, ForceMode::from_force(force))?;
    println!("restored snapshot: {}", result.snapshot);
    println!("files restored   : {}", result.restored);
    if let Some(safety) = &result.safety_snapshot
    {
        println!("pre-restore copy : {safety}");
    }
    return Ok(());
}

pub(in crate::cli) fn print_saves_history(game_root: &Path) -> Result<(), AppError>
{
    let records = save_history(game_root);
    // Restores are their own append-only log; showing them with the snapshots
    // makes a restore (and the safety snapshot taken before it) auditable.
    let restores = restore_history(game_root);
    if records.is_empty() && restores.is_empty()
    {
        println!("(no save provenance recorded)");
        return Ok(());
    }
    let pruned = records
        .iter()
        .filter(|record| record.get("available") == Some(&serde_json::Value::Bool(false)))
        .count();
    for record in records
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    for record in restores
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    print_pruned_snapshot_note(pruned);
    return Ok(());
}

/// Note that retention pruned snapshot directories still listed in the
/// append-only provenance log.
pub(in crate::cli) fn print_pruned_snapshot_note(pruned: usize)
{
    if pruned > 0
    {
        println!(
            "({pruned} snapshot(s) were pruned by retention; their provenance is kept but they cannot be restored)"
        );
    }
}
