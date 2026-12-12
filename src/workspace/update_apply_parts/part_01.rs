use crate::prelude::*;

/// Bounds on lock acquisition, verification evidence and disk headroom.
const LOCK_ATTEMPTS: u32 = 10_000;
const EVIDENCE_LIMIT: usize = 5;
const DISK_RESERVE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
use super::update_check::{DownloadInfo, UpdateCheckItem, check_updates};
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
