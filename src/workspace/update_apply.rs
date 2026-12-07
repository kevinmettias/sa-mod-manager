use crate::prelude::*;
use super::update_check::{check_updates, UpdateCheckItem};
use super::update_history::{list_mod_versions, restore_mod_version};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdatePlanItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_version: Option<String>,
    pub(crate) to_version: String,
    pub(crate) source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    pub(crate) include: bool,
    pub(crate) is_dependency: bool,
    pub(crate) dependency_of: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdatePlan
{
    pub(crate) version: u32,
    pub(crate) plan_id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) items: Vec<UpdatePlanItem>,
    pub(crate) skipped: Vec<String>,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateBatchItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_version: Option<String>,
    pub(crate) to_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) captured_key: Option<String>,
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateBatch
{
    pub(crate) version: u32,
    pub(crate) batch_id: String,
    pub(crate) plan_id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) items: Vec<UpdateBatchItem>,
    pub(crate) status: String,
    pub(crate) notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateApplyReport
{
    pub(crate) batch: UpdateBatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) environment_rebuilt: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateRollbackReport
{
    pub(crate) batch: UpdateBatch,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) environment_rebuilt: Option<String>,
}

static NEXT_PLAN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

fn plans_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("plans");
}

fn batches_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("batches");
}

/// Profile bundles captured before an update batch, named by batch id.
fn snapshots_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("snapshots");
}

fn plan_path(game_root: &Path, plan_id: &str) -> PathBuf
{
    return plans_root(game_root).join(format!("{}.json", safe_name(plan_id)));
}

fn batch_path(game_root: &Path, batch_id: &str) -> PathBuf
{
    return batches_root(game_root).join(format!("{}.json", safe_name(batch_id)));
}

fn next_plan_id() -> String
{
    let sequence = NEXT_PLAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    return format!("update-{}-{}", unix_now(), sequence);
}

fn active_profile(game_root: &Path) -> String
{
    let path = state_directory(game_root).join("active-profile");
    let text = fs::read_to_string(&path).unwrap_or_default();
    let trimmed = text.trim();
    return if trimmed.is_empty()
    {
        "default".to_string()
    }
    else
    {
        safe_name(trimmed)
    };
}

fn item_from_check(item: &UpdateCheckItem, is_dependency: bool) -> UpdatePlanItem
{
    return UpdatePlanItem {
        mod_id: item.mod_id.clone(),
        from_version: item.current_version.clone(),
        to_version: item.latest_version.clone(),
        source_kind: item.source_kind.clone(),
        page_url: item.page_url.clone(),
        include: true,
        is_dependency,
        dependency_of: Vec::new(),
    };
}

/// Build a reviewable update plan from confirmed manual sources. A single-mod
/// plan includes its out-of-date dependencies unless disabled; a library-wide
/// plan includes every mod with an available update.
pub(crate) fn build_update_plan(
    game_root: &Path,
    profile_name: &str,
    mod_id: Option<&str>,
    include_dependencies: bool,
    profile_only: bool,
) -> Result<UpdatePlan, AppError>
{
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
        selected.insert(mod_id.to_string(), item_from_check(item, false));
        if include_dependencies
        {
            let config_path = state_directory(game_root)
                .join("mods")
                .join(safe_name(mod_id))
                .join("mod.json");
            if let Ok(config) = read_mod_config_json(&config_path)
            {
                for dependency in super::update_check::required_dependency_ids(&config)
                {
                    let Some(dependency_item) = available.get(&dependency) else {
                        continue;
                    };
                    let entry = selected
                        .entry(dependency.clone())
                        .or_insert_with(|| item_from_check(dependency_item, true));
                    entry.is_dependency = true;
                    if !entry.dependency_of.contains(&mod_id.to_string())
                    {
                        entry.dependency_of.push(mod_id.to_string());
                    }
                }
            }
        }
    }
    else
    {
        for (id, item) in &available
        {
            selected.insert(id.clone(), item_from_check(item, false));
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
    if items.is_empty()
    {
        notes.push("no confirmed updates are available".to_string());
    }
    let plan_id = next_plan_id();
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

fn read_plan(game_root: &Path, plan_id: &str) -> Result<UpdatePlan, AppError>
{
    let path = plan_path(game_root, plan_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read update plan {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid update plan {}: {err}", path.display())));
}

fn write_batch(game_root: &Path, batch: &UpdateBatch) -> Result<(), AppError>
{
    fs::create_dir_all(batches_root(game_root))?;
    let text = serde_json::to_string_pretty(batch)
        .map_err(|err| AppError::Tool(format!("serialize update batch: {err}")))?;
    write_text_atomic(&batch_path(game_root, &batch.batch_id), &format!("{text}\n"))?;
    return Ok(());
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

fn read_batch(game_root: &Path, batch_id: &str) -> Result<UpdateBatch, AppError>
{
    let path = batch_path(game_root, batch_id);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read update batch {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid update batch {}: {err}", path.display())));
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
    let active = active_profile(game_root);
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
    match rebuild_environment(game_root, &active)
    {
        Ok(report) => return Some(report.environment_root),
        Err(err) => {
            notes.push(format!("environment not rebuilt: {err}"));
            return None;
        }
    }
}

/// Fetch the cached provider download for a mod, if one is known. Returns
/// `None` when the source has no direct URL, so the caller can report a manual
/// download instead.
fn cached_download(
    game_root: &Path,
    cache: &BTreeMap<String, super::update_check::UpdateCheckItem>,
    mod_id: &str,
) -> Result<Option<PathBuf>, AppError>
{
    let Some(item) = cache.get(mod_id) else {
        return Ok(None);
    };
    let Some(url) = item
        .download_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    else {
        return Ok(None);
    };
    let name = item
        .download_name
        .as_deref()
        .and_then(|name| std::path::Path::new(name).file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("update-archive.zip");
    let directory = state_directory(game_root)
        .join("downloads")
        .join("updates")
        .join(safe_name(mod_id));
    fs::create_dir_all(&directory)?;
    let destination = directory.join(name);
    super::update_provider::download_asset(
        url,
        &destination,
        item.download_sha256.as_deref(),
        4 * 1024 * 1024 * 1024,
    )?;
    return Ok(Some(destination));
}

/// Apply a plan using local archives (`mod-id=path`) or a provider download
/// recorded by the last check. Mods with neither are skipped and reported; the
/// batch records each result and the captured rollback key.
pub(crate) fn apply_update_plan(
    game_root: &Path,
    plan_id: &str,
    archives: &BTreeMap<String, PathBuf>,
    redeploy: bool,
) -> Result<UpdateApplyReport, AppError>
{
    let plan = read_plan(game_root, plan_id)?;
    let mut batch = UpdateBatch {
        version: 1,
        batch_id: format!("update-batch-{}-{}", unix_now(), NEXT_PLAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)),
        plan_id: plan.plan_id.clone(),
        created_unix: unix_now(),
        profile: plan.profile.clone(),
        items: Vec::new(),
        status: "running".to_string(),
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
                batch
                    .notes
                    .push(format!("profile snapshot: {}", export.path));
            }
            Err(err) => {
                batch
                    .notes
                    .push(format!("profile snapshot failed: {err}"));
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
    let cache = super::update_check::read_update_cache(game_root);
    let mut applied = std::collections::BTreeSet::new();
    for item in plan.items.iter().filter(|item| item.include)
    {
        let archive_path = if let Some(path) = archives.get(&item.mod_id)
        {
            Some(path.clone())
        }
        else
        {
            match cached_download(game_root, &cache, &item.mod_id)
            {
                Ok(path) => path,
                Err(err) => {
                    batch.items.push(UpdateBatchItem {
                        mod_id: item.mod_id.clone(),
                        from_version: item.from_version.clone(),
                        to_version: item.to_version.clone(),
                        captured_key: None,
                        status: "download-failed".to_string(),
                        error: Some(format!("{err}")),
                    });
                    continue;
                }
            }
        };
        let Some(archive) = archive_path else {
            batch.items.push(UpdateBatchItem {
                mod_id: item.mod_id.clone(),
                from_version: item.from_version.clone(),
                to_version: item.to_version.clone(),
                captured_key: None,
                status: "skipped-manual-download".to_string(),
                error: None,
            });
            continue;
        };
        let before: std::collections::BTreeSet<String> = list_mod_versions(game_root, &item.mod_id)
            .unwrap_or_default()
            .into_iter()
            .map(|entry| entry.key)
            .collect();
        match import_package_with_options_as(
            &archive,
            &options,
            false,
            false,
            Some(&item.mod_id),
        )
        {
            Ok(()) => {
                let captured_key = list_mod_versions(game_root, &item.mod_id)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|entry| !before.contains(&entry.key) && entry.reason == "pre-import")
                    .map(|entry| entry.key);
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
                batch.items.push(UpdateBatchItem {
                    mod_id: item.mod_id.clone(),
                    from_version: item.from_version.clone(),
                    to_version: item.to_version.clone(),
                    captured_key,
                    status: status.to_string(),
                    error: version_result.err().map(|err| format!("{err}")),
                });
                applied.insert(item.mod_id.clone());
            }
            Err(err) => {
                batch.items.push(UpdateBatchItem {
                    mod_id: item.mod_id.clone(),
                    from_version: item.from_version.clone(),
                    to_version: item.to_version.clone(),
                    captured_key: None,
                    status: "failed".to_string(),
                    error: Some(format!("{err}")),
                });
            }
        }
    }
    let failed = batch.items.iter().any(|item| item.status == "failed");
    let applied_count = batch
        .items
        .iter()
        .filter(|item| item.status.starts_with("applied"))
        .count();
    batch.status = if failed && applied_count > 0
    {
        "partially-applied".to_string()
    }
    else if failed
    {
        "failed".to_string()
    }
    else if applied_count == 0
    {
        "nothing-applied".to_string()
    }
    else
    {
        "applied".to_string()
    };
    let environment_rebuilt = if redeploy
    {
        redeploy_active_environment(game_root, &applied, &mut batch.notes)
    }
    else
    {
        None
    };
    write_batch(game_root, &batch)?;
    return Ok(UpdateApplyReport {
        batch,
        environment_rebuilt,
    });
}

pub(crate) fn rollback_update_batch(
    game_root: &Path,
    batch_id: &str,
    redeploy: bool,
) -> Result<UpdateRollbackReport, AppError>
{
    let mut batch = read_batch(game_root, batch_id)?;
    let mut restored = std::collections::BTreeSet::new();
    for item in batch.items.iter_mut().rev()
    {
        if item.status != "applied"
        {
            continue;
        }
        let Some(key) = item.captured_key.clone() else {
            item.status = "rollback-unavailable".to_string();
            continue;
        };
        match restore_mod_version(game_root, &item.mod_id, &key)
        {
            Ok(_) => {
                item.status = "rolled-back".to_string();
                restored.insert(item.mod_id.clone());
            }
            Err(err) => {
                item.status = "rollback-failed".to_string();
                item.error = Some(format!("{err}"));
            }
        }
    }
    batch.status = "rolled-back".to_string();
    let environment_rebuilt = if redeploy
    {
        redeploy_active_environment(game_root, &restored, &mut batch.notes)
    }
    else
    {
        None
    };
    write_batch(game_root, &batch)?;
    return Ok(UpdateRollbackReport {
        batch,
        environment_rebuilt,
    });
}

fn prune_record_dir(
    game_root: &Path,
    directory: &Path,
    kind: &str,
    keep: usize,
    dry_run: bool,
    removed: &mut usize,
    bytes: &mut u64,
) -> Result<(), AppError>
{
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
    files.sort_by_key(|path| {
        fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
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

/// Keep the newest `keep` update plans and batches; older files go to trash.
pub(crate) fn prune_records(
    game_root: &Path,
    keep: usize,
    dry_run: bool,
) -> Result<(usize, usize, u64), AppError>
{
    let mut plans = 0usize;
    let mut batches = 0usize;
    let mut bytes = 0u64;
    prune_record_dir(
        game_root,
        &plans_root(game_root),
        "update-plan",
        keep,
        dry_run,
        &mut plans,
        &mut bytes,
    )?;
    prune_record_dir(
        game_root,
        &batches_root(game_root),
        "update-batch",
        keep,
        dry_run,
        &mut batches,
        &mut bytes,
    )?;
    // Snapshots are keyed by batch id; retain the same number of them. Their
    // count is not reported separately, but their bytes are.
    let mut snapshots = 0usize;
    prune_record_dir(
        game_root,
        &snapshots_root(game_root),
        "update-snapshot",
        keep,
        dry_run,
        &mut snapshots,
        &mut bytes,
    )?;
    return Ok((plans, batches, bytes));
}

#[cfg(test)]
mod tests
{
    use super::*;

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn write_zip(path: &Path, name: &str, body: &[u8])
    {
        let file = fs::File::create(path).expect("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(name, options).expect("start zip entry");
        use std::io::Write;
        zip.write_all(body).expect("write zip entry");
        zip.finish().expect("finish zip");
    }

    fn fixture() -> (PathBuf, PathBuf, PathBuf)
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-apply-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).expect("create game");
        fs::write(game.join("gta_sa.exe"), b"exe").expect("write exe");
        let v1 = root.join("v1.zip");
        let v2 = root.join("v2.zip");
        write_zip(&v1, "Mod.asi", b"one");
        write_zip(&v2, "Mod.asi", b"two");
        return (root, v1, v2);
    }

    #[test]
    fn plans_applies_and_rolls_back_a_manual_update()
    {
        let (root, v1, v2) = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(&v1, &options, false, false, Some("m")).expect("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).expect("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).expect("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).expect("create profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .expect("write profile");
        let plan = build_update_plan(&game, "default", Some("m"), false, false).expect("plan");
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].mod_id, "m");
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());
        let applied = apply_update_plan(&game, &plan.plan_id, &archives, false).expect("apply");
        assert_eq!(applied.batch.status, "applied");
        let snapshot = state_directory(&game)
            .join("update")
            .join("snapshots")
            .join(format!("{}.json", applied.batch.batch_id));
        assert!(snapshot.is_file(), "the profile is snapshotted before applying");
        assert!(applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("profile snapshot")));
        let batches = list_update_batches(&game).expect("list batches");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].batch_id, applied.batch.batch_id);
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .expect("read source"),
            "two"
        );
        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, false).expect("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .expect("read source"),
            "one"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
