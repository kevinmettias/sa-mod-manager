



/// Say why a drifted environment was not rebuilt over.
fn note_unverified_environment(notes: &mut Vec<String>, verify: &CowVerifyReport)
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
        if verify.missing.len() + verify.changed.len() > EVIDENCE_LIMIT
        {
            ", â€¦"
        }
        else
        {
            ""
        }
    ));
}

/// Whether a rollback also rebuilds the active profile's environment.
#[derive(Clone, Copy)]
pub(crate) enum Redeployment
{
    Redeploy,
    Skip,
}

impl Redeployment
{
    fn is_redeploying(self) -> bool
    {
        return matches!(self, Redeployment::Redeploy);
    }
}

pub(crate) fn rollback_update_batch(
    game_root: &Path,
    batch_id: &str,
    redeploy: Redeployment,
) -> Result<UpdateRollbackReport, AppError>
{
    // Restoring library sources and the profile writes the same files an
    // import or deployment reads; serialize with them for the whole rollback.
    let run_lock = acquire_run_lock(game_root)?;
    return rollback_update_batch_locked(game_root, batch_id, redeploy, run_lock);
}

/// The rollback body, run while `run_lock` is held; the lock is moved into the
/// redeploy step so it is released exactly when the rebuild starts.
fn rollback_update_batch_locked(
    game_root: &Path,
    batch_id: &str,
    redeploy: Redeployment,
    run_lock: RunLock,
) -> Result<UpdateRollbackReport, AppError>
{
    let redeploy = redeploy.is_redeploying();
    let mut batch = read_batch(game_root, batch_id)?;
    if BatchState::parse(&batch.status) == Some(BatchState::RolledBack)
    {
        return Ok(UpdateRollbackReport {
            batch,
            environment_rebuilt: None,
        });
    }
    // Mark the rollback itself durable before the first restore. An interruption
    // then leaves `rollback-running` plus the per-item progress written below,
    // and a re-run continues with the items still marked `applied`.
    batch.transition(BatchState::RollbackRunning)?;
    write_batch(game_root, &batch)?;
    let mut restored = std::collections::BTreeSet::new();
    let mut incomplete = false;
    for index in (0..batch.items.len()).rev()
    {
        // Every status that may have changed the library source is rolled back,
        // including a failed version write, an import interrupted while
        // `applying`, and a previous rollback that failed (retried).
        // An item proven never to reach its import changed nothing, whatever
        // its status says.
        let mutated = matches!(
            batch.items[index].status.as_str(),
            "applying"
                | "applied"
                | "applied-version-write-failed"
                | "failed"
                | "rollback-failed"
                | "rollback-unavailable"
        ) && batch.items[index].reached_import != Some(false);
        if !mutated
        {
            continue;
        }
        let mod_id = batch.items[index].mod_id.clone();
        let Some(key) = batch.items[index].captured_key.clone() else {
            batch.items[index].status = "rollback-unavailable".to_string();
            batch.items[index].error = Some(
                "no pre-mutation version was recorded; this item cannot be restored".to_string(),
            );
            incomplete = true;
            write_batch(game_root, &batch)?;
            continue;
        };
        match restore_mod_version(game_root, &mod_id, &key)
        {
            Ok(_) => {
                batch.items[index].status = "rolled-back".to_string();
                batch.items[index].error = None;
                restored.insert(mod_id);
            }
            Err(err) => {
                batch.items[index].status = "rollback-failed".to_string();
                batch.items[index].error = Some(format!("{err}"));
                incomplete = true;
            }
        }
        write_batch(game_root, &batch)?;
    }
    // The per-mod versions restore sources/configs; the profile bundle restores
    // membership, order, options and any hand edits the batch may have changed.
    if let Some(recorded) = batch.snapshot.clone()
    {
        // Recorded by absolute path: once the game folder moved, the snapshot
        // is at the same place in the state folder it moved along with.
        let snapshot = crate::reporting::rehome_state_path(Path::new(&recorded), &state_directory(game_root));
        if snapshot.is_file()
        {
            // A mod whose restore failed (or had nothing to restore) still runs
            // its new files; its config must keep describing them, so the
            // snapshot restores the profile but not that mod's config.
            let unrestored: std::collections::BTreeSet<String> = batch
                .items
                .iter()
                .filter(|item| matches!(item.status.as_str(), "rollback-failed" | "rollback-unavailable"))
                .map(|item| safe_name(&item.mod_id))
                .collect();
            match super::profile_bundle::import_profile_bundle_keeping(
                game_root,
                super::profile_bundle::ProfileBundleRequest {
                    bundle_path: &snapshot,
                    name_override: Some(&batch.profile),
                    force: true,
                    activate: false,
                },
                &unrestored,
            )
            {
                Ok(imported) => batch.notes.push(format!(
                    "restored the pre-update profile snapshot ({} mod(s))",
                    imported.imported_mods
                )),
                Err(err) =>
                {
                    incomplete = true;
                    batch
                        .notes
                        .push(format!("could not restore the profile snapshot: {err}"));
                }
            }
        }
        else
        {
            incomplete = true;
            batch
                .notes
                .push(format!("profile snapshot {} is missing", snapshot.display()));
        }
    }
    let final_state = if incomplete
    {
        BatchState::RollbackIncomplete
    }
    else
    {
        BatchState::RolledBack
    };
    batch.transition(final_state)?;
    let environment_rebuilt = if redeploy
    {
        redeploy_after_batch(game_root, run_lock, &mut batch, &restored)?
    }
    else
    {
        write_batch(game_root, &batch)?;
        None
    };
    return Ok(UpdateRollbackReport {
        batch,
        environment_rebuilt,
    });
}

/// One record directory to prune and the running totals it updates.
struct RecordPrune<'a>
{
    directory: &'a Path,
    kind: &'a str,
    keep: usize,
    dry_run: bool,
    removed: &'a mut usize,
    bytes: &'a mut u64,
}

/// Keep the newest `keep` update plans and batches; older files go to trash.
pub(crate) fn prune_records(
    game_root: &Path,
    keep: usize,
    dry_run: DryRun,
) -> Result<(usize, usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let mut plans = 0usize;
    let mut batches = 0usize;
    let mut bytes = 0u64;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &plans_root(game_root),
            kind: "update-plan",
            keep,
            dry_run,
            removed: &mut plans,
            bytes: &mut bytes,
        },
    )?;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &batches_root(game_root),
            kind: "update-batch",
            keep,
            dry_run,
            removed: &mut batches,
            bytes: &mut bytes,
        },
    )?;
    // Snapshots are keyed by batch id; retain the same number of them. Their
    // count is not reported separately, but their bytes are.
    let mut snapshots = 0usize;
    prune_record_dir(
        game_root,
        RecordPrune {
            directory: &snapshots_root(game_root),
            kind: "update-snapshot",
            keep,
            dry_run,
            removed: &mut snapshots,
            bytes: &mut bytes,
        },
    )?;
    return Ok((plans, batches, bytes));
}

fn prune_record_dir(
    game_root: &Path,
    prune: RecordPrune<'_>,
) -> Result<(), AppError>
{
    let RecordPrune {
        directory,
        kind,
        keep,
        dry_run,
        removed,
        bytes,
    } = prune;
    let Ok(entries) = fs::read_dir(directory) else {
        return Ok(());
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect();
    if files.len() <= keep
    {
        return Ok(());
    }
    // Order by modification time, then by file name so equal timestamps keep a
    // deterministic retention order.
    files.sort_by_key(|path| {
        (
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok(),
            path.file_name().map(|name| name.to_os_string()),
        )
    });
    let remove_count = files.len() - keep;
    for path in files.into_iter().take(remove_count)
    {
        *bytes += fs::metadata(&path).map(|metadata| metadata.len()).unwrap_or(0);
        if !dry_run
        {
            super::trash::move_paths_to_trash(game_root, kind, &[path])?;
        }
        *removed += 1;
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
}
