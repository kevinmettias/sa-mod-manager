pub(crate) fn apply_update_plan(
    request: UpdateApplyRequest<'_>,
) -> Result<UpdateApplyReport, AppError>
{
    let UpdateApplyRequest {
        game_root,
        plan_id,
        archives,
        redeploy,
        stop_on_error,
        progress,
    } = request;
    // Importing replacements mutates library sources while a deployment may be
    // reading them; hold the same run lock as a deployment/import.
    let _run_lock = acquire_run_lock(game_root)?;
    before_game_state_write(game_root, "update-apply", StateWriteKind::Destructive)?;
    let plan = read_plan(game_root, plan_id)?;
    let mut batch = UpdateBatch {
        version: 1,
        batch_id: claim_record_id(&batches_root(game_root), "update-batch")?,
        plan_id: plan.plan_id.clone(),
        created_unix: unix_now(),
        profile: plan.profile.clone(),
        profile_revision: profile_manifest_hash(game_root, &plan.profile).ok(),
        items: Vec::new(),
        status: "running".to_string(),
        snapshot: None,
        environment_root: None,
        notes: Vec::new(),
    };
    // Snapshot the profile and its mod configs before changing any imported
    // source, so the whole batch has a restorable pre-update state beyond the
    // per-mod version history.
    if plan.items.iter().any(|item| item.include)
    {
        let snapshot = snapshots_root(game_root).join(format!(
            "{}.json",
            safe_name(&batch.batch_id)
        ));
        match super::profile_bundle::export_profile_bundle(
            game_root,
            &plan.profile,
            Some(&snapshot),
        )
        {
            Ok(export) => {
                batch.snapshot = Some(export.path.clone());
                batch
                    .notes
                    .push(format!("profile snapshot: {}", export.path));
            }
            Err(err) =>
            {
                return Err(err.context("capture the pre-update profile snapshot"));
            }
        }
    }
    let options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: plan.profile.clone(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let mut applied = std::collections::BTreeSet::new();
    let included: Vec<_> = plan.items.iter().filter(|item| item.include).collect();
    /// The dependency item(s) of `mod_id` whose update did not succeed.
    fn failed_dependencies<'a>(
        included: &[&'a UpdatePlanItem],
        unavailable: &std::collections::BTreeSet<String>,
        mod_id: &str,
    ) -> Vec<&'a str>
    {
        return included
            .iter()
            .filter(|item| item.is_dependency)
            .filter(|item| item.dependency_of.iter().any(|dependent| dependent == mod_id))
            .map(|item| item.mod_id.as_str())
            .filter(|id| unavailable.contains(*id))
            .collect();
    }
    /// The state a batch entry moves to.
    struct BatchItemState
    {
        status: String,
        error: Option<String>,
        captured_key: Option<String>,
    }

    /// Update the pre-recorded batch entry for a planned mod.
    fn set_batch_item(
        batch: &mut UpdateBatch,
        mod_id: &str,
        state: BatchItemState,
    )
    {
        let BatchItemState {
            status,
            error,
            captured_key,
        } = state;
        if let Some(entry) = batch.items.iter_mut().find(|entry| entry.mod_id == mod_id)
        {
            entry.status = status.to_string();
            entry.error = error;
            if captured_key.is_some()
            {
                entry.captured_key = captured_key;
            }
        }
    }
    // Journal the batch before any download or import: an interruption then
    // leaves a durable record naming every intended and every applied update.
    batch.items = included
        .iter()
        .map(|item| UpdateBatchItem {
            mod_id: item.mod_id.clone(),
            from_version: item.from_version.clone(),
            to_version: item.to_version.clone(),
            captured_key: None,
            archive_sha256: None,
            status: "pending".to_string(),
            error: None,
            reached_import: Some(false),
        })
        .collect();
    write_batch(game_root, &batch)?;
    let mut unavailable: std::collections::BTreeSet<String> =
        std::collections::BTreeSet::new();
    let mut stopped_after = 0usize;
    let report = |stage: String, received: u64, total: Option<u64>, completed: usize| {
        if let Some(callback) = progress
        {
            callback(UpdateApplyProgress {
                stage,
                received,
                total,
                completed,
                total_items: included.len(),
            });
        }
    };
    let skip_remaining = |batch: &mut UpdateBatch, from: usize| {
        for remaining in included.iter().skip(from)
        {
            set_batch_item(
                    batch,
                    &remaining.mod_id,
                    BatchItemState {
                        status: "skipped-after-error".to_string(),
                        error: None,
                        captured_key: None,
                    },
                );
        }
        return included.len() - from;
    };
/// What one successfully imported update writes back to the batch.
struct AppliedImport<'a>
{
    game_root: &'a Path,
    batch: &'a mut UpdateBatch,
    item: &'a UpdatePlanItem,
    rollback_key: Option<String>,
    applied: &'a mut BTreeSet<String>,
}

fn record_applied_import(import: AppliedImport<'_>) -> Result<(), AppError>
{
    let AppliedImport { game_root, batch, item, rollback_key, applied } = import;
        let version_result =
            set_mod_release_version(game_root, &item.mod_id, Some(&item.to_version), None);
        let status = if version_result.is_ok()
        {
            "applied"
        }
        else
        {
            "applied-version-write-failed"
        };
        set_batch_item(
            batch,
            &item.mod_id,
            BatchItemState {
                status: status.to_string(),
                error: version_result.err().map(|err| format!("{err}")),
                captured_key: rollback_key,
            },
        );
        write_batch(game_root, batch)?;
        applied.insert(item.mod_id.clone());
        return Ok(());
}
/// One item's terminal failure: record it, free the id, and stop the rest of
/// the batch when the request asked to.
struct UpdateItemFailure<'a>
{
    game_root: &'a Path,
    batch: &'a mut UpdateBatch,
    unavailable: &'a mut BTreeSet<String>,
    mod_id: &'a str,
    state: BatchItemState,
    stop_on_error: bool,
    index: usize,
}

let record_item_stop = |failure: UpdateItemFailure<'_>| -> Result<Option<usize>, AppError>
{
    set_batch_item(failure.batch, failure.mod_id, failure.state);
    write_batch(failure.game_root, failure.batch)?;
    failure.unavailable.insert(failure.mod_id.to_string());
    if !failure.stop_on_error
    {
        return Ok(None);
    }
    let skipped = skip_remaining(failure.batch, failure.index + 1);
    write_batch(failure.game_root, failure.batch)?;
    return Ok(Some(skipped));
};
    let mut stop_after_skipped: Option<usize> = None;
    for (index, item) in included.iter().enumerate()
    {
        if let Some(skipped) = stop_after_skipped.take()
        {
            stopped_after = skipped;
            break;
        }
        // A dependent must not be updated with a dependency that failed; the
        // original dependency remains installed, so skipping is safer than a
        // half-updated combination.
        let failed_dependencies =
            failed_dependencies(&included, &unavailable, &item.mod_id);
        if !failed_dependencies.is_empty()
        {
            set_batch_item(
                    &mut batch,
                    &item.mod_id,
                    BatchItemState {
                        status: "skipped-dependency-failed".to_string(),
                        error: Some(format!(
                    "required dependency update failed: {}",
                    failed_dependencies.join(", ")
                )),
                        captured_key: None,
                    },
                );
            write_batch(game_root, &batch)?;
            unavailable.insert(item.mod_id.clone());
            report(
                format!("skipped {} (dependency failed)", item.mod_id),
                0,
                None,
                index + 1,
            );
            continue;
        }
        report(
            if archives.contains_key(&item.mod_id)
            {
                format!("applying {}", item.mod_id)
            }
            else
            {
                format!("downloading {}", item.mod_id)
            },
            0,
            None,
            index,
        );
        let normalized = |hash: &str| {
            hash.trim()
                .strip_prefix("sha256:")
                .unwrap_or(hash)
                .to_ascii_lowercase()
        };
        let authorized_sha256: String;
        let archive_path = if let Some(path) = archives.get(&item.mod_id)
        {
            // A locally supplied archive is authorized by its explicit path,
            // but when the plan recorded a hash these bytes must still match it.
            let actual = match sha256_file(path)
            {
                Ok(hash) => hash,
                Err(err) =>
                {
                                        stop_after_skipped = record_item_stop(UpdateItemFailure {
                        game_root,
                        batch: &mut batch,
                        unavailable: &mut unavailable,
                        mod_id: &item.mod_id,
                        state: BatchItemState {
                        status: "failed".to_string(),
                        error: Some(format!("{err}")),
                        captured_key: None,
                    },
                        stop_on_error,
                        index,
                    })?;
                    continue;
                }
            };
            if let Some(expected) = item.download.sha256.as_deref()
                && normalized(&actual) != normalized(expected)
            {
                                stop_after_skipped = record_item_stop(UpdateItemFailure {
                    game_root,
                    batch: &mut batch,
                    unavailable: &mut unavailable,
                    mod_id: &item.mod_id,
                    state: BatchItemState {
                        status: "skipped-artifact-mismatch".to_string(),
                        error: Some(format!(
                        "local archive {} does not match the planned SHA-256",
                        path.display()
                    )),
                        captured_key: None,
                    },
                    stop_on_error,
                    index,
                })?;
                    continue;
            }
            authorized_sha256 = actual;
            Some(path.clone())
        }
        else
        {
            // A URL is not an immutable artifact identity. Without a SHA-256
            // the plan cannot authorize the bytes it would install.
            if item
                .download.sha256
                .as_deref()
                .map(str::trim)
                .filter(|hash| !hash.is_empty())
                .is_none()
            {
                                stop_after_skipped = record_item_stop(UpdateItemFailure {
                    game_root,
                    batch: &mut batch,
                    unavailable: &mut unavailable,
                    mod_id: &item.mod_id,
                    state: BatchItemState {
                        status: "skipped-unverified".to_string(),
                        error: Some(
                        "the plan has no SHA-256 for this download; supply a local \
                         archive or confirm a source that publishes a digest"
                            .to_string(),
                    ),
                        captured_key: None,
                    },
                    stop_on_error,
                    index,
                })?;
                    continue;
            }
            let download_progress = |received: u64, total: Option<u64>| {
                report(
                    format!("downloading {}", item.mod_id),
                    received,
                    total,
                    index,
                );
            };
            match plan_download(game_root, item, Some(&download_progress))
            {
                Ok(path) =>
                {
                    let Some(sha256) = item
                        .download
                        .sha256
                        .clone()
                        .filter(|hash| !hash.trim().is_empty())
                    else
                    {
                        return Err(AppError::Usage(format!(
                            "the plan for `{}` lost its SHA-256 after validation",
                            item.mod_id
                        )));
                    };
                    authorized_sha256 = sha256;
                    path
                }
                Err(err) => {
                                        stop_after_skipped = record_item_stop(UpdateItemFailure {
                        game_root,
                        batch: &mut batch,
                        unavailable: &mut unavailable,
                        mod_id: &item.mod_id,
                        state: BatchItemState {
                        status: "download-failed".to_string(),
                        error: Some(format!("{err}")),
                        captured_key: None,
                    },
                        stop_on_error,
                        index,
                    })?;
                    continue;
                }
            }
        };
        let Some(archive) = archive_path else {
            set_batch_item(
                    &mut batch,
                    &item.mod_id,
                    BatchItemState {
                        status: "skipped-manual-download".to_string(),
                        error: None,
                        captured_key: None,
                    },
                );
            write_batch(game_root, &batch)?;
            // Not updated, so anything depending on it must not be updated
            // either.
            unavailable.insert(item.mod_id.clone());
            continue;
        };
        // Capture the version being replaced and persist its key *before* the
        // import can touch the library source. An interruption any time after
        // this point can still roll the package back to the recorded version.
        let rollback_key = match super::update_history::capture_current_version(
            game_root,
            &item.mod_id,
            "pre-import",
        ) {
            Ok(entry) => entry.map(|entry| entry.key),
            Err(err) => {
                                stop_after_skipped = record_item_stop(UpdateItemFailure {
                    game_root,
                    batch: &mut batch,
                    unavailable: &mut unavailable,
                    mod_id: &item.mod_id,
                    state: BatchItemState {
                        status: "capture-failed".to_string(),
                        error: Some(format!("{err}")),
                        captured_key: None,
                    },
                    stop_on_error,
                    index,
                })?;
                    continue;
            }
        };
        set_batch_item(
                    &mut batch,
                    &item.mod_id,
                    BatchItemState {
                        status: "applying".to_string(),
                        error: None,
                        captured_key: rollback_key.clone(),
                    },
                );
        if let Some(entry) = batch
            .items
            .iter_mut()
            .find(|entry| entry.mod_id == item.mod_id)
        {
            entry.archive_sha256 = Some(authorized_sha256);
            entry.reached_import = Some(true);
        }
        write_batch(game_root, &batch)?;
        match import_package_with_options_as_preserving_capture(ImportRequest {
            package: &archive,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some(&item.mod_id),
        }) {
            Ok(()) => record_applied_import(AppliedImport {
                game_root,
                batch: &mut batch,
                item,
                rollback_key,
                applied: &mut applied,
            })?,
            Err(err) => {
                // The import may have swapped the source before failing on a
                // later write, so keep the rollback key on the failed item.
                                stop_after_skipped = record_item_stop(UpdateItemFailure {
                    game_root,
                    batch: &mut batch,
                    unavailable: &mut unavailable,
                    mod_id: &item.mod_id,
                    state: BatchItemState {
                        status: "failed".to_string(),
                        error: Some(format!("{err}")),
                        captured_key: rollback_key,
                    },
                    stop_on_error,
                    index,
                })?;
            }
        }
    }
    let attempted = batch
        .items
        .iter()
        .filter(|item| item.status != "skipped-after-error" && item.status != "pending")
        .count();
    report("finished".to_string(), 0, None, attempted);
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
        redeploy_active_environment(game_root, &applied, &mut batch.notes)
    }
    else
    {
        None
    };
    batch.environment_root = environment_rebuilt.clone();
    write_batch(game_root, &batch)?;
    return Ok(UpdateApplyReport {
        batch,
        environment_rebuilt,
    });
}
