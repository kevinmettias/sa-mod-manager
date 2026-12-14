//! Refusing a game restore while a save session, run, install, environment build or update batch is in flight.

use super::{Path, AppError, state_directory, fs};

pub(in crate::workspace::state_backup) fn ensure_restore_allowed(game_root: &Path) -> Result<(), AppError>
{
    if crate::workspace::active_session(game_root).is_some()
    {
        return Err(AppError::Usage(
            "a managed save session is active; finish or recover it before restoring state"
                .to_string(),
        ));
    }
    let state = state_directory(game_root);
    let pending = state.join("pending-runs");
    if fs::read_dir(&pending)
        .map(|entries| entries.flatten().next().is_some())
        .unwrap_or(false)
    {
        return Err(AppError::Usage(
            "a pending game run exists; clean it up before restoring state".to_string(),
        ));
    }
    // A run prepared from the command line is in the game folder just the
    // same. Restoring would put back a deploy history without its record, and
    // gc would then prune the journal and backups its cleanup needs.
    let applied = super::super::super::gc::applied_runs(game_root);
    if !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before restoring state",
            applied.join(", ")
        )));
    }
    if let Some(interrupted) = crate::planning::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted; run `recover` before restoring state",
            interrupted.txid
        )));
    }
    let deployments = state.join("deployments");
    if let Ok(entries) = fs::read_dir(&deployments)
    {
        for entry in entries.flatten()
        {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".building-")
            {
                return Err(AppError::Usage(
                    "an environment build is in progress; wait for it before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    let batches = state.join("update").join("batches");
    if let Ok(entries) = fs::read_dir(&batches)
    {
        for entry in entries.flatten()
        {
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let status = value.get("status").and_then(serde_json::Value::as_str);
            if matches!(
                status,
                Some("running" | "applying" | "rollback-running")
            )
            {
                return Err(AppError::Usage(
                    "an update batch is in progress; finish or roll it back before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    return Ok(());
}
