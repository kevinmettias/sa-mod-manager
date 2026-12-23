//! Runs an approved plan as a durable batch: authorizes each item's archive, captures its rollback key and imports it.

use super::{Serialize, UpdateBatch, Path, BTreeMap, PathBuf, AppError, acquire_run_lock, before_game_state_write, StateWriteKind, read_plan, claim_record_id, batches_root, unix_now, profile_manifest_hash, snapshots_root, safe_name, CommandOptions, BTreeSet, UpdateBatchItem, write_batch, set_batch_item, BatchItemState, UpdateItemFailure, failed_dependencies, planned_item_state, PlannedItemState, mark_batch_item, sha256_file, plan_download, import_package_with_options_as_preserving_capture, ImportRequest, record_applied_import, AppliedImport, finish_update_batch, UpdateBatchFinish};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateApplyReport
{
    pub(crate) batch: UpdateBatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) environment_rebuilt: Option<String>,
}

/// Apply a plan using local archives (`mod-id=path`) or a provider download
/// recorded by the last check. Mods with neither are skipped and reported; the
/// batch records each result and the captured rollback key.
#[derive(Clone, Debug, Default)]
pub(crate) struct UpdateApplyProgress
{
    pub(crate) stage: String,
    pub(crate) received: u64,
    pub(crate) total: Option<u64>,
    pub(crate) completed: usize,
    pub(crate) total_items: usize,
}

/// One update application: which plan, any supplied archives, and how to
/// redeploy and report.
pub(crate) struct UpdateApplyRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) plan_id: &'a str,
    pub(crate) archives: &'a BTreeMap<String, PathBuf>,
    pub(crate) redeploy: bool,
    pub(crate) stop_on_error: bool,
    pub(crate) progress: Option<&'a dyn Fn(UpdateApplyProgress)>,
}

/// Let package-declared executable plugins validate an update batch before
/// any snapshot, batch record or imported source is written.
fn validate_update_apply(
    game_root: &Path,
    plan: &super::plan_record::UpdatePlan,
    redeploy: bool,
    archives: &BTreeMap<String, PathBuf>,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_update_apply_with_plugins(
        &spec.plugins,
        game_root,
        plan,
        redeploy,
        archives,
    );
}

pub(super) fn validate_update_apply_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    plan: &super::plan_record::UpdatePlan,
    redeploy: bool,
    archives: &BTreeMap<String, PathBuf>,
) -> Result<(), AppError>
{
    if !plugins
        .iter()
        .any(|plugin| plugin.declares_operation(crate::capabilities::PluginOperation::ValidateUpdateApply))
    {
        return Ok(());
    }
    let plan_value = serde_json::to_value(plan)
        .map_err(|err| AppError::Tool(format!("serialize update plan: {err}")))?;
    let archive_ids: Vec<String> = archives.keys().cloned().collect();
    let payload = serde_json::json!({
        "plan": plan_value,
        "redeploy": redeploy,
        "archives": archive_ids,
    });
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateUpdateApply)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateUpdateApply.id(),
            &payload,
        )?;
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid update apply verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the update apply: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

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
    let run_lock = acquire_run_lock(game_root)?;
    let plan = read_plan(game_root, plan_id)?;
    validate_update_apply(game_root, &plan, redeploy, archives)?;
    before_game_state_write(game_root, "update-apply", StateWriteKind::Destructive)?;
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
        match super::super::profile_bundle::export_profile_bundle(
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
        return included.len().saturating_sub(from);
    };
let record_item_stop = |failure: UpdateItemFailure<'_>| -> Result<Option<usize>, AppError>
{
    set_batch_item(failure.batch, failure.mod_id, failure.state);
    write_batch(failure.game_root, failure.batch)?;
    failure.unavailable.insert(failure.mod_id.to_string());
    if !failure.stop_on_error
    {
        return Ok(None);
    }
    let skipped = skip_remaining(failure.batch, failure.index.saturating_add(1));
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
                index.saturating_add(1),
            );
            continue;
        }
        // Applying a plan made against another state of the mod would import
        // a removed mod again, or replace a version installed since with the
        // planned one.
        match planned_item_state(game_root, item)
        {
            PlannedItemState::AsPlanned => {}
            PlannedItemState::AlreadyApplied =>
            {
                mark_batch_item(game_root, &mut batch, &item.mod_id, "already-current")?;
                report(format!("{} is already current", item.mod_id), 0, None, index.saturating_add(1));
                continue;
            }
            PlannedItemState::Stale(detail) =>
            {
                stop_after_skipped = record_item_stop(UpdateItemFailure {
                    game_root,
                    batch: &mut batch,
                    unavailable: &mut unavailable,
                    mod_id: &item.mod_id,
                    state: BatchItemState {
                        status: "skipped-stale".to_string(),
                        error: Some(detail),
                        captured_key: None,
                    },
                    stop_on_error,
                    index,
                })?;
                continue;
            }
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
        let authorized_sha256: String;
        let archive_path = if let Some(path) = archives.get(&item.mod_id)
        {
            let normalized = |hash: &str| {
                hash.trim()
                    .strip_prefix("sha256:")
                    .unwrap_or(hash)
                    .to_ascii_lowercase()
            };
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
        let rollback_key = match super::super::update_history::capture_current_version(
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
        })
        {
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
    return finish_update_batch(UpdateBatchFinish {
        game_root,
        run_lock,
        batch,
        redeploy,
        applied: &applied,
        stopped_after,
    });
}
