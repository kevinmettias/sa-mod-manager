
pub(crate) fn build_update_plan(
    request: UpdatePlanRequest<'_>,
) -> Result<UpdatePlan, AppError>
{
    let UpdatePlanRequest {
        game_root,
        profile_name,
        mod_id,
        include_dependencies,
        profile_only,
    } = request;
    ensure_state(game_root)?;
    let report = check_updates(game_root)?;
    let mut available: BTreeMap<String, UpdateCheckItem> = BTreeMap::new();
    for item in report.items
    {
        if item.status == "update-available"
        {
            available.insert(item.mod_id.clone(), item);
        }
    }
    if profile_only
    {
        let profile_path = state_directory(game_root)
            .join("profiles")
            .join(format!("{}.json", safe_name(profile_name)));
        let profile = read_profile_json(&profile_path).map_err(|err| {
            AppError::Usage(format!(
                "profile `{profile_name}` is not readable: {err}"
            ))
        })?;
        let enabled: std::collections::BTreeSet<String> = profile
            .mods
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.id.clone())
            .collect();
        available.retain(|id, _| enabled.contains(id));
    }
    let mut selected: BTreeMap<String, UpdatePlanItem> = BTreeMap::new();
    let mut notes = Vec::new();
    if let Some(mod_id) = mod_id
    {
        let Some(item) = available.get(mod_id) else {
            return Err(AppError::Usage(format!(
                "mod `{mod_id}` has no available confirmed update; run `update check`"
            )));
        };
        let item_from_check_value_2 = item_from_check(item, UpdateItemOrigin::Direct);
        selected.insert(mod_id.to_string(), item_from_check_value_2);
        if include_dependencies
        {
            add_required_dependencies(game_root, mod_id, &available, &mut selected);
        }
    }
    else
    {
        for (id, item) in &available
        {
            let item_from_check_value = item_from_check(item, UpdateItemOrigin::Direct);
            selected.insert(id.clone(), item_from_check_value);
        }
    }
    // Dependencies first, then stable by id.
    let mut items: Vec<UpdatePlanItem> = selected.into_values().collect();
    items.sort_by(|left, right| {
        right
            .is_dependency
            .cmp(&left.is_dependency)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    // Review-plan context: each mod's compatibility with the installed game and
    // the known download footprint.
    if let Some(info) = read_game_version_info(game_root).ok().flatten()
    {
        let mut incompatible = Vec::new();
        for item in items.iter_mut()
        {
            let config_path = state_directory(game_root)
                .join("mods")
                .join(safe_name(&item.mod_id))
                .join("mod.json");
            let Ok(config) = read_mod_config_json(&config_path) else {
                continue;
            };
            let evaluation = evaluate_mod_game_compat(&config, &info);
            if evaluation.status == GameCompatStatus::ExplicitIncompatible
            {
                incompatible.push(item.mod_id.clone());
            }
            item.compatibility = Some(compatibility_label(evaluation.status));
        }
        if !incompatible.is_empty()
        {
            notes.push(format!(
                "explicitly incompatible with the installed game: {}",
                incompatible.join(", ")
            ));
        }
    }
    let download_bytes: u64 = items.iter().filter_map(|item| item.download.size).sum();
    if download_bytes > 0
    {
        notes.push(format!("provider downloads: {}", human_bytes(download_bytes)));
    }
    let manual_downloads = items
        .iter()
        .filter(|item| item.download.size.is_none())
        .count();
    if manual_downloads > 0
    {
        notes.push(format!(
            "{manual_downloads} update(s) have no known download size; some may need a manual \
             download or a local archive"
        ));
    }
    if items.is_empty()
    {
        notes.push("no confirmed updates are available".to_string());
    }
    let plan_id = claim_record_id(&plans_root(game_root), "update")?;
    let plan = UpdatePlan {
        version: 1,
        plan_id,
        created_unix: unix_now(),
        profile: profile_name.to_string(),
        items,
        skipped: report.skipped,
        notes,
    };
    write_update_plan(game_root, &plan)?;
    return Ok(plan);
}

/// Persist a plan after its review toggles change. Applying re-reads the file,
/// so the written `include` flags are the authority.
pub(crate) fn write_update_plan(
    game_root: &Path,
    plan: &UpdatePlan,
) -> Result<PathBuf, AppError>
{
    fs::create_dir_all(plans_root(game_root))?;
    let text = serde_json::to_string_pretty(plan)
        .map_err(|err| AppError::Tool(format!("serialize update plan: {err}")))?;
    let path = plan_path(game_root, &plan.plan_id);
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(path);
}

pub(crate) fn read_update_plan(
    game_root: &Path,
    plan_id: &str,
) -> Result<UpdatePlan, AppError>
{
    return read_plan(game_root, plan_id);
}

fn read_plan(game_root: &Path, plan_id: &str) -> Result<UpdatePlan, AppError>
{
    let path = plan_path(game_root, plan_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read update plan {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid update plan {}: {err}", path.display())));
}

/// Every readable update batch, newest first.
pub(crate) fn list_update_batches(
    game_root: &Path,
) -> Result<Vec<UpdateBatch>, AppError>
{
    let root = batches_root(game_root);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut batches = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !has_extension_equal_to(&path, "json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        if let Ok(batch) = serde_json::from_str::<UpdateBatch>(&text)
        {
            batches.push(batch);
        }
    }
    batches.sort_by_key(|batch| batch.created_unix);
    batches.reverse();
    return Ok(batches);
}

/// Rebuild the active environment once a batch's own work is done, and record
/// the outcome on the batch. Rebuilding takes the run lock itself, which the
/// batch holds, so a rebuild under it was always refused as "another run is
/// already in progress". The batch is written in its final state while the lock
/// is still held, the lock is released for the rebuild, and the outcome is
/// written back under the lock again, only while the batch is still in the
/// state recorded here: a rollback that began in between is never overwritten.
fn redeploy_after_batch(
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

fn write_batch(game_root: &Path, batch: &UpdateBatch) -> Result<(), AppError>
{
    let batch_path_value = batch_path(game_root, &batch.batch_id);
    return Journal::new(batch_path_value)
        .write("update batch", batch);
}

fn redeploy_active_environment(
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

fn read_batch(game_root: &Path, batch_id: &str) -> Result<UpdateBatch, AppError>
{
    let path = batch_path(game_root, batch_id);
    return Journal::new(path.clone())
        .read(&format!("update batch {}", path.display()))?
        .ok_or_else(|| AppError::Usage(format!("update batch {batch_id} was not found")));
}

/// Fetch the exact artifact the plan reviewed. The update cache is deliberately
/// not consulted: a later check that discovers a newer release must not change
/// what an already-approved plan installs. Returns `None` when the plan has no
/// direct URL, so the caller reports a manual download instead.
fn plan_download(
    game_root: &Path,
    item: &UpdatePlanItem,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    progress: Option<&dyn Fn(u64, Option<u64>)>,
) -> Result<Option<PathBuf>, AppError>
{
    let Some(url) = item
        .download.url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    else {
        return Ok(None);
    };
    let name = item
        .download.name
        .as_deref()
        .and_then(|name| std::path::Path::new(name).file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("update-archive.zip");
    let directory = state_directory(game_root)
        .join("downloads")
        .join("updates")
        .join(safe_name(&item.mod_id));
    fs::create_dir_all(&directory)?;
    let destination = directory.join(name);
    // Reuse a previous download only when it matches the plan's identity.
    if destination.is_file()
        && let Some(expected) = item.download.sha256.as_deref()
    {
        let expected = expected
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or(expected)
            .to_ascii_lowercase();
        let actual = sha256_file(&destination).unwrap_or_default();
        let actual = actual
            .strip_prefix("sha256:")
            .unwrap_or(&actual)
            .to_ascii_lowercase();
        if actual == expected
        {
            return Ok(Some(destination));
        }
    }
    match progress
    {
        Some(callback) =>
        {
            let mut on_bytes = |update: super::update_provider::DownloadProgress| {
                callback(update.received, update.total);
            };
            super::update_provider::download_asset_with_progress(
                super::update_provider::DownloadRequest {
                    url,
                    destination: &destination,
                    expected_sha256: item.download.sha256.as_deref(),
                    max_bytes: DISK_RESERVE_BYTES,
                },
                &mut on_bytes,
            )?;
        }
        None =>
        {
            super::update_provider::download_asset(
                url,
                &destination,
                item.download.sha256.as_deref(),
                DISK_RESERVE_BYTES,
            )?;
        }
    }
    return Ok(Some(destination));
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
