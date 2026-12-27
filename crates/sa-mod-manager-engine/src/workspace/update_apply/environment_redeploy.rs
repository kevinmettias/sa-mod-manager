//! Rebuilds the active environment after a batch changed its mods, refusing to rebuild over a drifted one.

use super::{log_warn, Path, RunLock, UpdateBatch, AppError, write_batch, acquire_run_lock, read_batch, read_active_profile, state_directory, read_profile_json, environment_status, verify_environment, rebuild_environment, CowVerifyReport};

const EVIDENCE_LIMIT: usize = 5;

/// Rebuild the active environment once a batch's own work is done, and record
/// the outcome on the batch. Rebuilding takes the run lock itself, which the
/// batch holds, so a rebuild under it was always refused as "another run is
/// already in progress". The batch is written in its final state while the lock
/// is still held, the lock is released for the rebuild, and the outcome is
/// written back under the lock again, only while the batch is still in the
/// state recorded here: a rollback that began in between is never overwritten.
pub(super) fn redeploy_after_batch(
    game_root: &Path,
    run_lock: RunLock,
    batch: &mut UpdateBatch,
    changed: &std::collections::BTreeSet<String>,
) -> Result<Option<String>, AppError>
{
    write_batch(game_root, batch)?;
    drop(run_lock);
    let mut notes = Vec::new();
    let rebuilt = redeploy_active_environment(game_root, changed, &mut notes);
    if rebuilt.is_none() && notes.is_empty()
    {
        return Ok(None);
    }
    batch.notes.extend(notes);
    if rebuilt.is_some()
    {
        batch.environment_root = rebuilt.clone();
    }
    match acquire_run_lock(game_root)
    {
        Ok(_lock) =>
        {
            let current = read_batch(game_root, &batch.batch_id)?;
            if current.status == batch.status
            {
                write_batch(game_root, batch)?;
            }
        }
        Err(err) => log_warn!(
            "the environment outcome was not recorded on update batch {}: {err}",
            batch.batch_id
        ),
    }
    return Ok(rebuilt);
}

pub(super) fn redeploy_active_environment(
    game_root: &Path,
    applied: &std::collections::BTreeSet<String>,
    notes: &mut Vec<String>,
) -> Option<String>
{
    if applied.is_empty()
    {
        return None;
    }
    let active = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{active}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return None;
    };
    if !profile.mods.iter().any(|entry| applied.contains(&entry.id))
    {
        return None;
    }
    match environment_status(game_root, &active)
    {
        Ok(status) if status.built => {}
        _ => return None,
    }
    // Do not force a rebuild over an environment that no longer matches its
    // manifest: that would destroy unmanaged changes. Report instead.
    match verify_environment(game_root, &active)
    {
        Ok(verify) if verify.ok => {}
        Ok(verify) =>
        {
            note_unverified_environment(notes, &verify);
            return None;
        }
        Err(err) =>
        {
            notes.push(format!("environment not rebuilt: verification failed: {err}"));
            return None;
        }
    }
    return match rebuild_environment(game_root, &active)
    {
        Ok(report) => Some(report.environment_root),
        Err(err) => {
            notes.push(format!("environment not rebuilt: {err}"));
            None
        }
    };
}

/// Say why a drifted environment was not rebuilt over.
pub(super) fn note_unverified_environment(notes: &mut Vec<String>, verify: &CowVerifyReport)
{
    let mut paths = verify.missing.iter().chain(verify.changed.iter());
    let sample = paths
        .by_ref()
        .take(EVIDENCE_LIMIT)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    notes.push(format!(
        "environment not rebuilt: it does not verify ({} missing, {} changed; {}{}); \
         rebuild it explicitly to replace the drifted files",
        verify.missing.len(),
        verify.changed.len(),
        sample,
        if verify.missing.len().saturating_add(verify.changed.len()) > EVIDENCE_LIMIT
        {
            ", …"
        }
        else
        {
            ""
        }
    ));
}
