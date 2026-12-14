//! Finishes an update batch: outcome notes, the final state, and the optional environment rebuild.

use super::{UpdateApplyReport, AppError, BatchState, redeploy_after_batch, write_batch, Path, RunLock, UpdateBatch, BTreeSet};

pub(super) fn finish_update_batch(finish: UpdateBatchFinish<'_>) -> Result<UpdateApplyReport, AppError>
{
    let UpdateBatchFinish { game_root, run_lock, mut batch, redeploy, applied, stopped_after } = finish;
    if stopped_after > 0
    {
        batch.notes.push(format!(
            "stopped after the first failure; {stopped_after} remaining update(s) were not \
             attempted"
        ));
    }
    // Distinguish outcome kinds, so a download failure is not mistaken for an
    // import failure or a partial application.
    let mut results = Vec::new();
    for status in [
        "applied",
        "applied-version-write-failed",
        "download-failed",
        "failed",
        "skipped-manual-download",
        "skipped-dependency-failed",
        "skipped-stale",
        "already-current",
        "skipped-after-error",
    ]
    {
        let count = batch
            .items
            .iter()
            .filter(|item| item.status == status)
            .count();
        if count > 0
        {
            results.push(format!("{count} {status}"));
        }
    }
    if !results.is_empty()
    {
        batch.notes.push(format!("results: {}", results.join(", ")));
    }
    let failed = batch.items.iter().any(|item| {
        item.status == "failed"
            || matches!(
                item.status.as_str(),
                "skipped-unverified" | "skipped-artifact-mismatch"
            )
    });
    let applied_count = batch
        .items
        .iter()
        .filter(|item| item.status.starts_with("applied"))
        .count();
    let final_state = if failed && applied_count > 0
    {
        BatchState::PartiallyApplied
    }
    else if failed
    {
        BatchState::Failed
    }
    else if applied_count == 0
    {
        BatchState::NothingApplied
    }
    else
    {
        BatchState::Applied
    };
    batch.transition(final_state)?;
    let environment_rebuilt = if redeploy
    {
        redeploy_after_batch(game_root, run_lock, &mut batch, applied)?
    }
    else
    {
        write_batch(game_root, &batch)?;
        None
    };
    return Ok(UpdateApplyReport {
        batch,
        environment_rebuilt,
    });
}

/// Finish a batch: record outcome notes, decide the final state, and rebuild
/// the active environment when asked.
pub(super) struct UpdateBatchFinish<'a>
{
    pub(super) game_root: &'a Path,
    /// The batch's run lock, released before the environment is rebuilt.
    pub(super) run_lock: RunLock,
    pub(super) batch: UpdateBatch,
    pub(super) redeploy: bool,
    pub(super) applied: &'a BTreeSet<String>,
    pub(super) stopped_after: usize,
}
