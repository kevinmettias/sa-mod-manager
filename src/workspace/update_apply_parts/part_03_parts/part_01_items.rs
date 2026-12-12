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

/// How a planned update stands against the mod as it is now. The plan
/// reviewed one mod at one version; a mod removed since, or moved to another
/// version some other way, is not what it reviewed.
enum PlannedItemState
{
    /// Still at the version the plan updates from.
    AsPlanned,
    /// Already at the planned version, by an earlier apply of this plan.
    AlreadyApplied,
    /// Removed, or at a version the plan did not start from.
    Stale(String),
}

fn planned_item_state(game_root: &Path, item: &UpdatePlanItem) -> PlannedItemState
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(&item.mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return PlannedItemState::Stale(format!(
            "`{}` is no longer installed; make a new plan",
            item.mod_id
        ));
    };
    // The installed version as the update check that made the plan read it.
    let installed = super::update_check::installed_release_version(&config);
    let planned_from = super::update_check::recorded_version(item.from_version.as_deref());
    if installed == planned_from
    {
        return PlannedItemState::AsPlanned;
    }
    if installed == super::update_check::recorded_version(Some(&item.to_version))
    {
        return PlannedItemState::AlreadyApplied;
    }
    return PlannedItemState::Stale(format!(
        "`{}` is at {} now, not the {} this plan updates from; make a new plan",
        item.mod_id,
        installed.as_deref().unwrap_or("no recorded version"),
        planned_from.as_deref().unwrap_or("unversioned build")
    ));
}

/// The state a batch entry moves to.
struct BatchItemState

{

    status: String,

    error: Option<String>,

    captured_key: Option<String>,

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

/// What one successfully imported update writes back to the batch.
struct AppliedImport<'a>
{
    game_root: &'a Path,
    batch: &'a mut UpdateBatch,
    item: &'a UpdatePlanItem,
    rollback_key: Option<String>,
    applied: &'a mut BTreeSet<String>,
}

/// Record a terminal state for one batch item and persist the batch.
fn mark_batch_item(
    game_root: &Path,
    batch: &mut UpdateBatch,
    mod_id: &str,
    status: &str,
) -> Result<(), AppError>
{
    set_batch_item(
        batch,
        mod_id,
        BatchItemState {
            status: status.to_string(),
            error: None,
            captured_key: None,
        },
    );
    return write_batch(game_root, batch);
}

fn finish_update_batch(finish: UpdateBatchFinish<'_>) -> Result<UpdateApplyReport, AppError>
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


/// Finish a batch: record outcome notes, decide the final state, and rebuild
/// the active environment when asked.
struct UpdateBatchFinish<'a>
{
    game_root: &'a Path,
    /// The batch's run lock, released before the environment is rebuilt.
    run_lock: RunLock,
    batch: UpdateBatch,
    redeploy: bool,
    applied: &'a BTreeSet<String>,
    stopped_after: usize,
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

