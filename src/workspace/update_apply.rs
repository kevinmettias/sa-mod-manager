use super::update_check::{DownloadInfo, UpdateCheckItem, check_updates};
use crate::prelude::*;

/// Bounds on lock acquisition, verification evidence and disk headroom.
const LOCK_ATTEMPTS: u32 = 10_000;
const EVIDENCE_LIMIT: usize = 5;
const DISK_RESERVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
use super::transaction::Journal;
use super::update_history::restore_mod_version;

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
    /// Source confidence of the update check that produced this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<f32>,
    /// The exact artifact reviewed: applying uses these, never the current
    /// update cache, so a later check cannot substitute another release.
    #[serde(flatten)]
    pub(crate) download: DownloadInfo,
    /// Evaluation of the current mod against the installed game version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) compatibility: Option<String>,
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
    /// SHA-256 of the archive actually authorized for this item's import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) archive_sha256: Option<String>,
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
    /// Whether the item reached its import, the step that changes the mod.
    /// `Some(false)` proves it changed nothing (it failed earlier, on its
    /// archive say), so a rollback leaves it alone. Absent in batches written
    /// before this was recorded, which are rolled back as if it had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reached_import: Option<bool>,
}

/// Durable batch states. `rolled-back` is terminal; every other forward
/// transition (including a re-run of a failed rollback) is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatchState
{
    Running,
    Applied,
    PartiallyApplied,
    Failed,
    NothingApplied,
    RollbackRunning,
    RolledBack,
    RollbackIncomplete,
}

impl BatchState
{
    fn parse(value: &str) -> Option<Self>
    {
        return match value
        {
            "running" => Some(Self::Running),
            "applied" => Some(Self::Applied),
            "partially-applied" => Some(Self::PartiallyApplied),
            "failed" => Some(Self::Failed),
            "nothing-applied" => Some(Self::NothingApplied),
            "rollback-running" => Some(Self::RollbackRunning),
            "rolled-back" => Some(Self::RolledBack),
            "rollback-incomplete" => Some(Self::RollbackIncomplete),
            _ => None,
        };
    }

    fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Running => "running",
            Self::Applied => "applied",
            Self::PartiallyApplied => "partially-applied",
            Self::Failed => "failed",
            Self::NothingApplied => "nothing-applied",
            Self::RollbackRunning => "rollback-running",
            Self::RolledBack => "rolled-back",
            Self::RollbackIncomplete => "rollback-incomplete",
        };
    }

    fn can_transition_to(self, next: Self) -> bool
    {
        return self != Self::RolledBack || next == Self::RolledBack;
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateBatch
{
    pub(crate) version: u32,
    pub(crate) batch_id: String,
    pub(crate) plan_id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    /// The profile's manifest hash captured when the batch started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile_revision: Option<String>,
    pub(crate) items: Vec<UpdateBatchItem>,
    pub(crate) status: String,
    /// The pre-update profile bundle snapshot, restored by a batch rollback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) snapshot: Option<String>,
    /// The environment root rebuilt by the active deployment engine, when one
    /// was built for the active profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) environment_root: Option<String>,
    pub(crate) notes: Vec<String>,
}

impl UpdateBatch
{
    /// Move to `next`, refusing to leave the terminal rolled-back state.
    fn transition(&mut self, next: BatchState) -> Result<(), AppError>
    {
        if let Some(current) = BatchState::parse(&self.status)
            && !current.can_transition_to(next)
        {
            return Err(AppError::Tool(format!(
                "invalid update-batch transition {} -> {}",
                current.as_str(),
                next.as_str()
            )));
        }
        self.status = next.as_str().to_string();
        return Ok(());
    }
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

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static NEXT_PLAN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Profile bundles captured before an update batch, named by batch id.
fn snapshots_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("snapshots");
}

fn plan_path(game_root: &Path, plan_id: &str) -> PathBuf
{
    return plans_root(game_root).join(format!("{}.json", safe_name(plan_id)));
}

fn plans_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("plans");
}

fn batch_path(game_root: &Path, batch_id: &str) -> PathBuf
{
    return batches_root(game_root).join(format!("{}.json", safe_name(batch_id)));
}

fn batches_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("update").join("batches");
}

/// Reserve a `<prefix>-<seconds>-<n>` id by creating its record file in
/// `directory`, so no other process (whose counter also starts at zero) can
/// take it: two plans or batches within one second would otherwise share a
/// file, and the second would overwrite the first (a batch's rollback
/// snapshot included). The record is written over the empty reservation; a
/// reservation left empty by a crash is skipped by every reader.
fn claim_record_id(directory: &Path, prefix: &str) -> Result<String, AppError>
{
    fs::create_dir_all(directory)
        .with_context(|| format!("create {}", directory.display()))?;
    let seconds = unix_now();
    // literal: allow bounded search for a free id within one second
    for _ in 0..LOCK_ATTEMPTS
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let sequence = NEXT_PLAN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let id = format!("{prefix}-{seconds}-{sequence}");
        let path = directory.join(format!("{}.json", safe_name(&id)));
        match fs::OpenOptions::new().write(true).create_new(true).open(&path)
        {
            Ok(_) => return Ok(id),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(AppError::from(err).context(format!("reserve {}", path.display())));
            }
        }
    }
    return Err(AppError::Tool(format!(
        "could not reserve a unique {prefix} id in {}",
        directory.display()
    )));
}

/// Whether a plan item was chosen directly or pulled in as a dependency.
#[derive(Clone, Copy)]
enum UpdateItemOrigin
{
    Direct,
    Dependency,
}

impl UpdateItemOrigin
{
    fn is_dependency(self) -> bool
    {
        return matches!(self, UpdateItemOrigin::Dependency);
    }
}

fn compatibility_label(status: GameCompatStatus) -> String
{
    return match status
    {
        GameCompatStatus::Compatible => "compatible",
        GameCompatStatus::ExplicitIncompatible => "explicit-incompatible",
        GameCompatStatus::Unknown => "unknown",
        GameCompatStatus::NotDeclared => "not-declared",
    }
    .to_string();
}

/// Add a mod's required dependencies to the selected update items.
fn add_required_dependencies(
    game_root: &Path,
    mod_id: &str,
    available: &BTreeMap<String, UpdateCheckItem>,
    selected: &mut BTreeMap<String, UpdatePlanItem>,
)
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return;
    };
    for dependency in super::update_check::required_dependency_ids(&config)
    {
        let Some(dependency_item) = available.get(&dependency) else {
            continue;
        };
        let entry = selected
            .entry(dependency.clone())
            .or_insert_with(|| item_from_check(dependency_item, UpdateItemOrigin::Dependency));
        entry.is_dependency = true;
        if !entry.dependency_of.contains(&mod_id.to_string())
        {
            entry.dependency_of.push(mod_id.to_string());
        }
    }
}

fn item_from_check(item: &UpdateCheckItem, origin: UpdateItemOrigin) -> UpdatePlanItem
{
    return UpdatePlanItem {
        mod_id: item.mod_id.clone(),
        from_version: item.current_version.clone(),
        to_version: item.latest_version.clone(),
        source_kind: item.source_kind.clone(),
        page_url: item.page_url.clone(),
        include: true,
        is_dependency: origin.is_dependency(),
        dependency_of: Vec::new(),
        confidence: item.confidence,
        download: item.download.clone(),
        compatibility: None,
    };
}

/// Build a reviewable update plan from confirmed manual sources. A single-mod
/// plan includes its out-of-date dependencies unless disabled; a library-wide
/// plan includes every mod with an available update.
/// What an update plan covers.
pub(crate) struct UpdatePlanRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) mod_id: Option<&'a str>,
    pub(crate) include_dependencies: bool,
    pub(crate) profile_only: bool,
}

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
        // Applying a plan made against another state of the mod would import
        // a removed mod again, or replace a version installed since with the
        // planned one.
        match planned_item_state(game_root, item)
        {
            PlannedItemState::AsPlanned => {}
            PlannedItemState::AlreadyApplied =>
            {
                mark_batch_item(game_root, &mut batch, &item.mod_id, "already-current")?;
                report(format!("{} is already current", item.mod_id), 0, None, index + 1);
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
            ", …"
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


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the update plan under judgment is what these name.
    const SAMPLE_DOWNLOAD_SIZE: u64 = 10;
    const SAMPLE_ITEM_COUNT: usize = 2;

    // scope: allow: the counter only makes generated names unique within this process and carries no other state
    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn write_zip(path: &Path, name: &str, body: &[u8])
    {
        let file = fs::File::create(path).fixture("create zip");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(name, options).fixture("start zip entry");
        use std::io::Write;
        zip.write_all(body).fixture("write zip entry");
        zip.finish().fixture("finish zip");
    }

    /// Fixture paths handed back by `fixture`.
    struct UpdateFixture
    {
        root: PathBuf,
        v1: PathBuf,
        v2: PathBuf,
    }

    fn fixture() -> UpdateFixture
    {
        // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-apply-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let game = root.join("game");
        fs::create_dir_all(&game).fixture("create game");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        let v1 = root.join("v1.zip");
        let v2 = root.join("v2.zip");
        write_zip(&v1, "Mod.asi", b"one");
        write_zip(&v2, "Mod.asi", b"two");
        return UpdateFixture { root, v1, v2 };
    }

    /// Two imported mods, each with a confirmed manual update to 2.0 and no
    /// local archive, so applying must fail on the download.
    /// Fixture paths handed back by `two_mods_with_pending_updates`.
    struct PendingUpdateCase
    {
        root: PathBuf,
        game: PathBuf,
    }

    fn two_mods_with_pending_updates() -> PendingUpdateCase
    {
        let UpdateFixture { root, v1, v2: _v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        for id in ["a", "b"]
        {
            import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some(id),
        })
                .fixture("import");
            set_mod_release_version(&game, id, Some("1.0"), Some("numeric"))
                .fixture("release version");
            let source = ModUpdateSource {
                kind: "manual".to_string(),
                manual_latest_version: Some("2.0".to_string()),
                confirmed: true,
                ..Default::default()
            };
            set_mod_update_source(&game, id, Some(&source)).fixture("source");
        }
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("profile");
        return PendingUpdateCase { root, game };
    }


    #[test]
    fn a_failed_dependency_skips_its_dependent()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        for id in a_failed_dependency_skips_its_dependent_cases()
        {
            import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some(id),
        })
                .fixture("import");
        }
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("profile");
        let plan_id = "plan-deps";
        let plan = serde_json::json!({
            "version": 1,
            "plan_id": plan_id,
            "created_unix": 1,
            "profile": "default",
            "items": [
                {
                    "mod_id": "dep",
                    "to_version": "2.0",
                    "source_kind": "manual",
                    "include": true,
                    "is_dependency": true,
                    "dependency_of": ["m"]
                },
                {
                    "mod_id": "m",
                    "to_version": "2.0",
                    "source_kind": "manual",
                    "include": true,
                    "is_dependency": false,
                    "dependency_of": []
                }
            ],
            "skipped": [],
            "notes": []
        });
        let plans = state_directory(&game).join("update").join("plans");
        fs::create_dir_all(&plans).fixture("plans");
        fs::write(
            plans.join(format!("{plan_id}.json")),
            serde_json::to_string(&plan).fixture("plan"),
        )
        .fixture("write plan");
        let mut archives = BTreeMap::new();
        archives.insert("dep".to_string(), root.join("missing-dep.zip"));
        archives.insert("m".to_string(), v2.clone());
        let applied =
            apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    }).fixture("apply");
        let statuses: BTreeMap<&str, &str> = applied
            .batch
            .items
            .iter()
            .map(|item| (item.mod_id.as_str(), item.status.as_str()))
            .collect();
        assert_eq!(statuses["dep"], "failed");
        assert_eq!(statuses["m"], "skipped-dependency-failed");
        // The dependent was not imported despite its valid archive.
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_failed_dependency_skips_its_dependent`, declared apart from the logic that reads them.
    fn a_failed_dependency_skips_its_dependent_cases() -> Vec<&'static str>
    {
        return vec!["dep", "m"];
    }

    #[test]
    fn a_rolled_back_batch_cannot_transition_again()
    {
        let mut batch = UpdateBatch {
            version: 1,
            batch_id: "b".to_string(),
            plan_id: "p".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: Vec::new(),
            status: "rolled-back".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        assert!(batch.transition(BatchState::Applied).is_err());
        assert!(batch.transition(BatchState::RolledBack).is_ok());
        assert_eq!(batch.status, "rolled-back");
    }

    #[test]
    fn an_interrupted_rollback_resumes_from_its_durable_progress()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v1");
        import_package_with_options_as(ImportRequest {
            package: &v2,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v2");
        let captured_key = list_mod_versions(&game, "m")
            .fixture("versions")
            .into_iter()
            .find(|entry| entry.reason == "pre-import")
            .map(|entry| entry.key)
            .fixture("pre-import capture");
        // An earlier rollback restored this item, then was terminated before it
        // could finish the batch or write the terminal state.
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-rollback-interrupted".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key.clone()),
                    archive_sha256: None,
                    status: "rolled-back".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "n".to_string(),
                    from_version: None,
                    to_version: "2.0".to_string(),
                    captured_key: None,
                    archive_sha256: None,
                    status: "pending".to_string(),
                    error: None,
                    reached_import: None,
                },
            ],
            status: "rollback-running".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write interrupted rollback");
        let rolled = rollback_update_batch(&game, "batch-rollback-interrupted", Redeployment::Skip)
            .fixture("resume rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        let restored_item = rolled
            .batch
            .items
            .iter()
            .find(|item| item.mod_id == "m")
            .fixture("restored item");
        assert_eq!(
            restored_item.status, "rolled-back",
            "already-restored progress is kept, not repeated"
        );
        // Re-running a completed rollback is a no-op rather than rescanning.
        let again = rollback_update_batch(&game, "batch-rollback-interrupted", Redeployment::Skip)
            .fixture("second rollback");
        assert_eq!(again.batch.status, "rolled-back");
        assert!(again.environment_rebuilt.is_none());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_interrupted_batch_rolls_back_only_applied_items()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v1");
        import_package_with_options_as(ImportRequest {
            package: &v2,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v2");
        let captured_key = list_mod_versions(&game, "m")
            .fixture("versions")
            .into_iter()
            .find(|entry| entry.reason == "pre-import")
            .map(|entry| entry.key)
            .fixture("pre-import capture");
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-interrupted".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key),
                    archive_sha256: None,
                    status: "applied".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "n".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: None,
                    archive_sha256: None,
                    status: "pending".to_string(),
                    error: None,
                    reached_import: None,
                },
            ],
            status: "running".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write interrupted batch");
        let rolled =
            rollback_update_batch(&game, "batch-interrupted", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one",
            "the applied item is restored from its captured version"
        );
        let pending = rolled
            .batch
            .items
            .iter()
            .find(|item| item.mod_id == "n")
            .fixture("pending item");
        assert_eq!(
            pending.status, "pending",
            "an item that was never applied is left alone"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn rollback_restores_version_write_failures_and_retries_failed_items()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v1");
        import_package_with_options_as(ImportRequest {
            package: &v2,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v2");
        let captured_key = list_mod_versions(&game, "m")
            .fixture("versions")
            .into_iter()
            .find(|entry| entry.reason == "pre-import")
            .map(|entry| entry.key)
            .fixture("pre-import capture");
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-rollback-statuses".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key.clone()),
                    archive_sha256: None,
                    status: "applied-version-write-failed".to_string(),
                    error: None,
                    reached_import: None,
                },
                UpdateBatchItem {
                    mod_id: "m".to_string(),
                    from_version: Some("1.0".to_string()),
                    to_version: "2.0".to_string(),
                    captured_key: Some(captured_key),
                    archive_sha256: None,
                    status: "rollback-failed".to_string(),
                    error: Some("previous failure".to_string()),
                    reached_import: None,
                },
            ],
            status: "partially-applied".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let rolled =
            rollback_update_batch(&game, "batch-rollback-statuses", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert!(rolled
            .batch
            .items
            .iter()
            .all(|item| item.status == "rolled-back"));
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one",
            "the pre-import version is restored"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn rollback_without_a_recorded_identity_is_incomplete()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v1");
        import_package_with_options_as(ImportRequest {
            package: &v2,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
            .fixture("import v2");
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-no-key".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: vec![UpdateBatchItem {
                mod_id: "m".to_string(),
                from_version: Some("1.0".to_string()),
                to_version: "2.0".to_string(),
                captured_key: None,
                archive_sha256: None,
                status: "applied".to_string(),
                error: None,
                reached_import: None,
            }],
            status: "applied".to_string(),
            snapshot: None,
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let rolled = rollback_update_batch(&game, "batch-no-key", Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rollback-incomplete");
        assert_eq!(rolled.batch.items[0].status, "rollback-unavailable");
        assert!(
            rolled.batch.items[0]
                .error
                .as_deref()
                .unwrap_or_default()
                .contains("cannot be restored"),
            "{:?}",
            rolled.batch.items[0].error
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn the_batch_outline_is_durable_before_mutation()
    {
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan =
            build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
        let saw_pending = std::cell::RefCell::new(false);
        let callback = |_: UpdateApplyProgress| {
            if *saw_pending.borrow()
            {
                return;
            }
            let directory = state_directory(&game).join("update").join("batches");
            let Ok(entries) = fs::read_dir(directory) else {
                return;
            };
            for entry in entries.flatten()
            {
                let Ok(text) = fs::read_to_string(entry.path()) else {
                    continue;
                };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                    continue;
                };
                let pending = value
                    .get("items")
                    .and_then(serde_json::Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .any(|item| item["status"] == "pending")
                    })
                    .unwrap_or(false);
                if pending
                {
                    *saw_pending.borrow_mut() = true;
                }
            }
        };
        let _ = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: Some(&callback),
    })
        .fixture("apply");
        assert!(
            *saw_pending.borrow(),
            "the batch record must already name pending items before downloads/imports run"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn plan_items_bind_the_artifact_identity()
    {
        let item = UpdateCheckItem {
            mod_id: "m".to_string(),
            current_version: Some("1.0".to_string()),
            latest_version: "2.0".to_string(),
            scheme: "numeric".to_string(),
            relation: "newer".to_string(),
            status: "update-available".to_string(),
            source_kind: "github".to_string(),
            page_url: Some("https://example.invalid/m".to_string()),
            download: DownloadInfo {
                url: Some("https://example.invalid/m.zip".to_string()),
                name: Some("m.zip".to_string()),
                sha256: Some("sha256:abc".to_string()),
                size: Some(SAMPLE_DOWNLOAD_SIZE),
            },
            evidence: None,
            confidence: Some(1.0),
            checked_unix: 1,
        };
        let planned = item_from_check(&item, UpdateItemOrigin::Direct);
        assert_eq!(
            planned.download.url.as_deref(),
            Some("https://example.invalid/m.zip")
        );
        assert_eq!(planned.download.sha256.as_deref(), Some("sha256:abc"));
        assert_eq!(planned.download.name.as_deref(), Some("m.zip"));
        assert_eq!(planned.download.size, Some(SAMPLE_DOWNLOAD_SIZE));
    }

    #[test]
    fn apply_reports_progress_stages()
    {
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan =
            build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        // the callback runs on this thread inside the test body, and a runtime cell is the simplest way to collect from it
        let events = std::cell::RefCell::new(Vec::new());
        let callback = |progress: UpdateApplyProgress| {
            events.borrow_mut().push(progress);
        };
        let _ = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: Some(&callback),
    })
        .fixture("apply");
        let events = events.into_inner();
        assert!(events
            .iter()
            .any(|progress| progress.stage == "applying a"));
        assert!(events
            .iter()
            .any(|progress| progress.stage == "applying b"));
        assert_eq!(events.last().fixture("finished").stage, "finished");
        assert!(events.iter().all(|progress| progress.total_items == SAMPLE_ITEM_COUNT));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn applying_updates_is_refused_while_another_run_holds_the_lock()
    {
        let UpdateFixture { root, v1: _v1, v2: _v2 } = fixture();
        let game = root.join("game");
        let held = acquire_run_lock(&game).expect("first run lock");
        let error = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: "unused",
        archives: &BTreeMap::new(),
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .expect_err("a second writer must be refused");
        assert!(
            format!("{error}").contains("another run is already in progress"),
            "{error}"
        );
        let error = rollback_update_batch(&game, "unused", Redeployment::Skip)
            .expect_err("rollback is a writer too");
        assert!(
            format!("{error}").contains("another run is already in progress"),
            "{error}"
        );
        drop(held);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn stop_on_error_skips_the_remaining_updates()
    {
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan =
            build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        assert_eq!(plan.items.len(), SAMPLE_ITEM_COUNT);
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: true,
        progress: None,
    })
            .fixture("apply");
        let failed = applied
            .batch
            .items
            .iter()
            .filter(|item| item.status == "failed")
            .count();
        let skipped = applied
            .batch
            .items
            .iter()
            .filter(|item| item.status == "skipped-after-error")
            .count();
        assert_eq!(failed, 1);
        assert_eq!(skipped, 1);
        assert!(applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("stopped after the first failure")));
        assert_eq!(applied.batch.status, "failed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn continue_on_error_tries_the_remaining_updates()
    {
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan =
            build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");
        assert_eq!(applied.batch.items.len(), SAMPLE_ITEM_COUNT);
        assert!(applied
            .batch
            .items
            .iter()
            .all(|item| item.status == "failed"));
        assert!(applied
            .batch
            .notes
            .iter()
            .all(|note| !note.contains("stopped after the first failure")));
        assert!(
            applied
                .batch
                .notes
                .iter()
                .any(|note| note.contains("results:") && note.contains("2 failed")),
            "the batch distinguishes outcome kinds: {:?}",
            applied.batch.notes
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_batch_whose_items_failed_before_importing_rolls_back_cleanly()
    {
        // Both archives were missing, so nothing was captured or imported.
        // The rollback still counted the `failed` items as changed and with
        // no captured version called them unrestorable: the batch could
        // never become `rolled-back`, on any re-run.
        let PendingUpdateCase { root, game } = two_mods_with_pending_updates();
        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("a".to_string(), root.join("missing-a.zip"));
        archives.insert("b".to_string(), root.join("missing-b.zip"));
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");

        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.items);
        assert!(
            rolled
                .batch
                .items
                .iter()
                .all(|item| item.status != "rollback-unavailable"),
            "{:?}",
            rolled.batch.items
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_plan_never_overwrites_another_process_plan_made_in_the_same_second()
    {
        // Plan ids were `update-<seconds>-<counter>`, and every process's
        // counter starts at zero: two `update plan` commands within a second
        // wrote the same file, so applying the first reviewed plan id
        // installed the second plan. The plan below would get exactly the id
        // another process's plan already has.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-plan-id-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(state_directory(&game).join("profiles")).fixture("create fixture");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(
            state_directory(&game).join("profiles").join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let taken = format!(
            "update-{}-{}",
            unix_now(),
            NEXT_PLAN.load(std::sync::atomic::Ordering::Relaxed)
        );
        fs::create_dir_all(plans_root(&game)).fixture("create plans");
        let plan_path_value = plan_path(&game, &taken);
        fs::write(plan_path_value, "another process's plan").fixture("write plan");

        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: None,
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");

        assert_ne!(plan.plan_id, taken, "a fresh id is chosen");
        assert_eq!(
            fs::read_to_string(plan_path(&game, &taken)).fixture("read"),
            "another process's plan",
            "the other plan is untouched"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_whose_restore_fails_keeps_the_config_of_its_live_files()
    {
        // The batch rollback re-imports the pre-update profile snapshot with
        // force, which also rewrote the mod's mod.json. When the mod's own
        // restore had just failed, its source stayed at the new version while
        // its config described the old one.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");
        let key = applied.batch.items[0].captured_key.clone().fixture("captured key");
        let library = state_directory(&game).join("library").join("m");
        fs::write(
            library.join("versions").join(&key).join("source").join("Mod.asi"),
            b"damaged",
        )
        .fixture("damage the captured version");

        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.items[0].status, "rollback-failed");
        assert_eq!(
            fs::read_to_string(library.join("source").join("Mod.asi")).fixture("read source"),
            "two",
            "the live source stays at the new version"
        );
        let config = read_mod_config_json(&config_path).fixture("read config");
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            config.release_version.as_deref(),
            Some("2.0"),
            "the config still describes the files it deploys"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_applied_update_no_longer_reports_itself_available()
    {
        // Applying 1.0 -> 2.0 wrote the new version to mod.json but left the
        // update check's cached result, so the badge, the panel and `update
        // status` still offered 1.0 -> 2.0 until the owner checked again.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
            .fixture("write profile");
        let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
        let plan = build_update_plan(UpdatePlanRequest {
            game_root: &game,
            profile_name: "default",
            mod_id: Some("m"),
            include_dependencies: false,
            profile_only: false,
        })
        .fixture("plan");
        assert_eq!(
            crate::workspace::read_update_cache(&game).get("m").map(|item| item.status.clone()).as_deref(),
            Some("update-available")
        );
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());

        apply_update_plan(UpdateApplyRequest {
            game_root: &game,
            plan_id: &plan.plan_id,
            archives: &archives,
            redeploy: false,
            stop_on_error: false,
            progress: None,
        })
        .fixture("apply");

        let cached = crate::workspace::read_update_cache(&game);
        assert!(
            cached.get("m").is_none_or(|item| item.status != "update-available"),
            "the applied update is not offered again: {:?}",
            cached.get("m").map(|item| (&item.current_version, &item.status))
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn plans_applies_and_rolls_back_a_manual_update()
    {
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let version_dir = state_directory(&game).join("game");
        fs::create_dir_all(&version_dir).fixture("version dir");
        fs::write(
            version_dir.join("version.json"),
            r#"{"version":1,"adapter":"gta-sa","variant":"sa-1.0-us","display":"1.0 US","detected_unix":1,"generation":1,"evidence":[]}"#,
        )
        .fixture("version record");
        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].mod_id, "m");
        assert_eq!(
            plan.items[0].compatibility.as_deref(),
            Some("not-declared"),
            "the review plan evaluates compatibility against the installed version"
        );
        assert!(
            plan.notes
                .iter()
                .any(|note| note.contains("manual download")),
            "a source without a known download size is called out"
        );
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");
        assert_eq!(applied.batch.status, "applied");
        assert!(
            applied.batch.items[0].captured_key.is_some(),
            "the rollback identity is recorded with the applied item"
        );
        assert!(
            applied.batch.profile_revision.is_some(),
            "the batch records the profile revision it started from"
        );
        let snapshot = state_directory(&game)
            .join("update")
            .join("snapshots")
            .join(format!("{}.json", applied.batch.batch_id));
        assert!(snapshot.is_file(), "the profile is snapshotted before applying");
        assert_eq!(
            applied.batch.snapshot.as_deref(),
            Some(snapshot.display().to_string().as_str())
        );
        assert!(applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("profile snapshot")));
        // A later edit changes the profile; a batch rollback must restore the
        // pre-update bundle, not just the mod sources.
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[],"launch_args":["-changed"]}"#,
        )
        .fixture("edit profile after apply");
        let batches = list_update_batches(&game).fixture("list batches");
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
            .fixture("read source"),
            "two"
        );
        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert!(
            rolled
                .batch
                .notes
                .iter()
                .any(|note| note.contains("restored the pre-update profile snapshot"))
        );
        let restored_profile =
            read_profile_json(&profiles.join("default.json")).fixture("restored profile");
        assert!(
            restored_profile.launch_args.is_empty(),
            "the batch rollback restores the pre-update profile"
        );
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn an_update_plan_never_applies_to_a_mod_that_changed_since_it_was_made()
    {
        // A plan records the version each update starts from, but applying
        // it never looked: a plan for 1.0 -> 2.0 applied after the owner had
        // installed 3.0 replaced 3.0 with 2.0, and one applied after the mod
        // was removed imported it again.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
            .fixture("write profile");
        let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
        let plan = build_update_plan(UpdatePlanRequest {
            game_root: &game,
            profile_name: "default",
            mod_id: Some("m"),
            include_dependencies: false,
            profile_only: false,
        })
        .fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());
        let apply = || {
            return apply_update_plan(UpdateApplyRequest {
                game_root: &game,
                plan_id: &plan.plan_id,
                archives: &archives,
                redeploy: false,
                stop_on_error: false,
                progress: None,
            })
            .fixture("apply");
        };
        let library_source = state_directory(&game).join("library").join("m").join("source").join("Mod.asi");
        let before = fs::read_to_string(&library_source).fixture("read source");

        // The owner installs 3.0 after the plan was made.
        set_mod_release_version(&game, "m", Some("3.0"), Some("numeric")).fixture("newer version");
        let applied = apply();
        assert_eq!(applied.batch.items[0].status, "skipped-stale");
        assert_eq!(fs::read_to_string(&library_source).fixture("read source"), before, "3.0 is not replaced");
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            read_mod_config_json(&config_path).fixture("read config").release_version.as_deref(),
            Some("3.0")
        );

        // The owner removes the mod; the old plan must not bring it back.
        crate::workspace::remove_mod(&game, "m", crate::workspace::LibraryRetention::Discard).fixture("remove");
        let applied = apply();
        assert_eq!(applied.batch.items[0].status, "skipped-stale");
        assert!(!config_path.exists(), "the removed mod is not imported again");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn an_update_batch_and_its_rollback_rebuild_the_environment_they_change()
    {
        // Applying and rolling back a batch hold the run lock, and rebuilding
        // the environment takes it too: every rebuild was refused as "another
        // run is already in progress", so the environment kept launching the
        // version the batch had just replaced or restored.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
        .fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let config = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config).fixture("add to profile");
        let built = crate::workspace::build_environment(&game, "default").fixture("build");
        let deployed = || {
            let file = collect_files_recursive(Path::new(&built.environment_root))
                .fixture("list the environment")
                .into_iter()
                .find(|file| file.file_name().is_some_and(|name| name == "Mod.asi"))
                .fixture("the mod is deployed");
            return fs::read_to_string(file).fixture("read the deployed mod");
        };
        assert_eq!(deployed(), "one");
        let plan = build_update_plan(UpdatePlanRequest {
            game_root: &game,
            profile_name: "default",
            mod_id: Some("m"),
            include_dependencies: false,
            profile_only: false,
        })
        .fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());

        let applied = apply_update_plan(UpdateApplyRequest {
            game_root: &game,
            plan_id: &plan.plan_id,
            archives: &archives,
            redeploy: true,
            stop_on_error: false,
            progress: None,
        })
        .fixture("apply");

        assert_eq!(applied.batch.status, "applied");
        assert!(applied.environment_rebuilt.is_some(), "{:?}", applied.batch.notes);
        assert_eq!(deployed(), "two", "the environment launches the update");
        let recorded = read_batch(&game, &applied.batch.batch_id).fixture("read the batch");
        assert!(recorded.environment_root.is_some(), "the rebuild is recorded on the batch");

        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Redeploy)
            .fixture("roll back");

        assert_eq!(rolled.batch.status, "rolled-back");
        assert!(rolled.environment_rebuilt.is_some(), "{:?}", rolled.batch.notes);
        assert_eq!(deployed(), "one", "the environment launches the restored version");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_batch_restores_its_snapshot_after_the_game_folder_moved()
    {
        // A batch records its pre-update profile snapshot by absolute path.
        // Once the game folder moved, that path named the old place, and the
        // rollback ended incomplete with the snapshot "missing" though it had
        // moved along with the batch.
        let UpdateFixture { root, v1, .. } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
        .fixture("import v1");
        let snapshot = snapshots_root(&game).join("batch-moved.json");
        let export = crate::workspace::profile_bundle::export_profile_bundle(&game, "default", Some(&snapshot))
            .fixture("snapshot the profile");
        let batch = UpdateBatch {
            version: 1,
            batch_id: "batch-moved".to_string(),
            plan_id: "plan".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            profile_revision: None,
            items: Vec::new(),
            status: "applied".to_string(),
            snapshot: Some(export.path.clone()),
            environment_root: None,
            notes: Vec::new(),
        };
        write_batch(&game, &batch).fixture("write batch");
        let moved = root.join("moved");
        copy_tree_contents(&game, &moved).fixture("copy the game folder");
        fs::remove_dir_all(&game).fixture("remove the old game folder");

        let rolled = rollback_update_batch(&moved, "batch-moved", Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.status, "rolled-back", "{:?}", rolled.batch.notes);
        assert!(!game.exists(), "nothing is written to the old place");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
    #[test]
    fn a_drifted_environment_is_not_rebuilt_after_an_update()
    {
        // An environment that no longer matches its manifest holds changes
        // made inside it. A redeploy after an update says so and leaves it to
        // an explicit rebuild; once that branch went into a helper it only
        // noted the refusal and rebuilt the environment anyway.
        let UpdateFixture { root, v1, .. } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        })
        .fixture("import v1");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
            .fixture("write profile");
        let config = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config).fixture("add to profile");
        let built = crate::workspace::build_environment(&game, "default").fixture("build");
        let deployed = collect_files_recursive(Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "Mod.asi"))
            .fixture("the mod is deployed");
        fs::write(&deployed, "edited in the environment").fixture("change the environment");
        let applied: BTreeSet<String> = ["m".to_string()].into_iter().collect();
        let mut notes = Vec::new();

        let rebuilt = redeploy_active_environment(&game, &applied, &mut notes);

        assert!(rebuilt.is_none(), "a drifted environment is not rebuilt: {notes:?}");
        assert_eq!(fs::read_to_string(&deployed).fixture("read"), "edited in the environment");
        assert!(notes.iter().any(|note| note.contains("does not verify")), "{notes:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
