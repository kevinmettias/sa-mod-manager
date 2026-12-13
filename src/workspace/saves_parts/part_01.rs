use crate::prelude::*;

/// Snapshot retention defaults to ten and is bounded at one hundred.
const DEFAULT_SNAPSHOT_RETENTION: usize = 10;
const MAX_SNAPSHOT_RETENTION: usize = 100;
use crate::workspace::saves_reconstruction::{append_jsonl, provenance_path};
use super::saves_reconstruction::{is_save_slot_name, snapshot_candidates_for_adapter};
use std::sync::atomic::{AtomicU64, Ordering};

/// Distinguishes snapshots taken in the same second (for example the automatic
/// pre-restore safety snapshot and the snapshot it is restoring).
// scope: allow: the counter only makes generated names unique within this process and carries no other state
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

fn snapshot_id(profile: &str, created_unix: u64) -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!(
        "save-{}-{created_unix}-{}-{sequence}",
        safe_name(profile),
        std::process::id()
    );
}

/// Per-run overrides supplied by CLI flags.
#[derive(Clone, Debug, Default)]
pub(crate) struct SavePolicyOverrides
{
    pub(crate) mode: Option<SaveBackupMode>,
    pub(crate) save_root: Option<PathBuf>,
    pub(crate) backup_dir: Option<PathBuf>,
    pub(crate) retention: Option<usize>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct SavePolicyFile
{
    mode: Option<SaveBackupMode>,
    save_root: Option<PathBuf>,
    backup_dir: Option<PathBuf>,
    retention: Option<usize>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveFile
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) mtime_unix: u64,
    pub(crate) slot: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SnapshotFile
{
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
    pub(crate) mtime_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SaveSnapshot
{
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) reason: String,
    pub(crate) directory: String,
    pub(crate) files: Vec<SnapshotFile>,
    pub(crate) total_bytes: u64,
    /// The save folder the snapshot copied. A backup folder can be shared by
    /// every game, each with a `default` profile; this tells their snapshots
    /// apart. Absent from snapshots taken before it was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) save_root: Option<String>,
}

/// The snapshots one profile's retention and reuse consider: its own, of its
/// save folder, in a backup folder other games may share.
pub(crate) struct SnapshotScope<'a>
{
    pub(crate) backup_dir: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) save_root: Option<&'a Path>,
}

impl SnapshotScope<'_>
{
    /// Whether `snapshot` is one of this scope's. A snapshot recorded before
    /// snapshots named their save folder may be of any folder; it counts as
    /// this profile's, as it always did.
    pub(crate) fn is_holding(&self, snapshot: &SaveSnapshot) -> bool
    {
        if snapshot.profile != self.profile
        {
            return false;
        }
        let (Some(recorded), Some(save_root)) = (snapshot.save_root.as_deref(), self.save_root) else {
            return true;
        };
        let folded = |path: &Path| {
            return path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
        };
        return folded(Path::new(recorded)) == folded(save_root);
    }
}

/// Resolve the effective policy field by field: CLI > profile > config > default.
pub(crate) fn resolve_save_policy(
    game_root: &Path,
    profile_name: &str,
    overrides: &SavePolicyOverrides,
) -> ResolvedSavePolicy
{
    let mut policy = crate::settings::configured_save_policy();
    if let Some(file) = profile_save_policy(game_root, profile_name)
    {
        apply_policy_file(&mut policy, &file);
    }
    if let Some(mode) = overrides.mode
    {
        policy.mode = mode;
    }
    if let Some(root) = &overrides.save_root
    {
        policy.save_root = Some(root.clone());
    }
    if let Some(dir) = &overrides.backup_dir
    {
        policy.backup_dir = Some(dir.clone());
    }
    if let Some(retention) = overrides.retention
    {
        policy.retention = Some(retention);
    }
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    // An EFLC-bound profile prefers the standalone EFLC save folder.
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or_else(|| profile_variant(game_root, profile_name).ok().flatten());
    // A typed relative folder is the one it names now: a snapshot records the
    // save folder it read, and a restore read it again from anywhere.
    let backup_dir = crate::reporting::absolute_path(
        policy
            .backup_dir
            .clone()
            .unwrap_or_else(|| state_directory(game_root).join("save-backups")),
    );
    let retention = policy
        .retention
        .unwrap_or(DEFAULT_SNAPSHOT_RETENTION)
        .clamp(1, MAX_SNAPSHOT_RETENTION);
    return ResolvedSavePolicy {
        adapter,
        mode: policy.mode,
        save_root: policy
            .save_root
            .clone()
            .map(crate::reporting::absolute_path)
            .or_else(|| discover_save_root_for_variant(adapter, variant.as_deref(), None).ok()),
        backup_dir,
        retention,
    };
}

fn profile_save_policy(game_root: &Path, profile_name: &str) -> Option<SavePolicyFile>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path).ok()?;
    let value = profile.extra.get("save_policy")?;
    return serde_json::from_value(value.clone()).ok();
}

fn apply_policy_file(policy: &mut SavePolicy, file: &SavePolicyFile)
{
    if let Some(mode) = file.mode
    {
        policy.mode = mode;
    }
    if file.save_root.is_some()
    {
        policy.save_root = file.save_root.clone();
    }
    if file.backup_dir.is_some()
    {
        policy.backup_dir = file.backup_dir.clone();
    }
    if let Some(retention) = file.retention
    {
        policy.retention = Some(retention);
    }
}

/// Persist a profile-level save policy (stored in the profile's `extra` map).
/// `None` fields fall back to the global config/defaults.
pub(crate) fn set_profile_save_policy(
    game_root: &Path,
    profile_name: &str,
    policy: &SavePolicyOverrides,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if policy.mode.is_none()
        && policy.save_root.is_none()
        && policy.backup_dir.is_none()
        && policy.retention.is_none()
    {
        profile.extra.remove("save_policy");
        return write_profile_json(game_root, &profile);
    }
    let mut policy_fields = serde_json::Map::new();
    if let Some(mode) = policy.mode
    {
        policy_fields.insert(
            "mode".to_string(),
            serde_json::Value::String(mode.label().to_string()),
        );
    }
    // Stored as the folders they name now: runs read them from any working
    // folder, where a relative one names another.
    if let Some(root) = &policy.save_root
    {
        policy_fields.insert(
            "save_root".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(root.clone()).display().to_string()),
        );
    }
    if let Some(dir) = &policy.backup_dir
    {
        policy_fields.insert(
            "backup_dir".to_string(),
            serde_json::Value::String(crate::reporting::absolute_path(dir.clone()).display().to_string()),
        );
    }
    if let Some(retention) = policy.retention
    {
        policy_fields.insert(
            "retention".to_string(),
            serde_json::Value::Number(retention.into()),
        );
    }
    profile
        .extra
        .insert("save_policy".to_string(), serde_json::Value::Object(policy_fields));
    return write_profile_json(game_root, &profile);
}

/// Find the save root for a specific adapter, or `GTA San Andreas User Files`
/// when no adapter is known. Explicit wins; otherwise check the
/// OneDrive/Documents locations this machine actually uses, preferring one that
/// already contains a save. Returns an error only when nothing exists.
pub(crate) fn discover_save_root_for_adapter(
    adapter: Option<GameAdapterId>,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    return discover_save_root_for_variant(adapter, None, explicit);
}

/// Same discovery, but an `eflc` variant prefers `Rockstar Games\EFLC` over the
/// GTA IV folder when both exist (standalone Episodes installs keep their own).
pub(crate) fn discover_save_root_for_variant(
    adapter: Option<GameAdapterId>,
    variant: Option<&str>,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    if let Some(root) = explicit
    {
        return Ok(root.to_path_buf());
    }
    let prefer_eflc = adapter
        .map(|adapter| adapter.is_save_folder_preferring_eflc(variant))
        .unwrap_or(false);
    let candidates = ordered_save_candidates(
        adapter,
        if prefer_eflc
        {
            EflcPreference::Prefer
        }
        else
        {
            EflcPreference::Ignore
        },
    );
    let with_saves: Vec<&PathBuf> = candidates
        .iter()
        .filter(|candidate| candidate.is_dir())
        .filter(|candidate| {
            scan_saves_for_adapter(candidate, adapter)
                .map(|saves| !saves.is_empty())
                .unwrap_or(false)
        })
        .collect();
    if let Some(first) = with_saves.first()
    {
        if with_saves.len() > 1
        {
            log_warn!(
                "several save folders contain saves ({}); using {} — set save_root to choose",
                with_saves
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                first.display()
            );
        }
        return Ok((*first).clone());
    }
    if let Some(existing) = candidates.iter().find(|candidate| candidate.is_dir())
    {
        return Ok(existing.clone());
    }
    return Err(AppError::Usage(
        "could not find the game's save folder (the game may not have been launched yet); set save_root in the config or pass --save-root"
            .to_string(),
    ));
}

/// Whether the EFLC save folder is preferred when both exist.
#[derive(Clone, Copy)]
enum EflcPreference
{
    Prefer,
    Ignore,
}

impl EflcPreference
{
    fn is_preferred(self) -> bool
    {
        return matches!(self, EflcPreference::Prefer);
    }
}

fn ordered_save_candidates(adapter: Option<GameAdapterId>, eflc: EflcPreference) -> Vec<PathBuf>
{
    let prefer_eflc = eflc.is_preferred();
    let mut candidates = save_root_candidates(adapter);
    if prefer_eflc
    {
        candidates.sort_by_key(|path| {
            !path
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with("eflc")
        });
    }
    return candidates;
}

fn save_root_candidates(adapter: Option<GameAdapterId>) -> Vec<PathBuf>
{
    return save_root_candidates_from(adapter, &DocumentHomes::current());
}

fn save_root_candidates_from(adapter: Option<GameAdapterId>, homes: &DocumentHomes) -> Vec<PathBuf>
{
    let locations = adapter
        .unwrap_or(GameAdapterId::GtaSa)
        .save_locations();
    let mut candidates = Vec::new();
    let documents = homes.documents();
    for folder in locations.documents_folders
    {
        for home in &documents
        {
            let mut path = home.clone();
            for segment in *folder
            {
                path = path.join(segment);
            }
            candidates.push(path);
        }
    }
    if let Some(folder) = locations.local_app_data_folder
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        // Preferred over the Documents fallback.
        let mut path = PathBuf::from(local);
        for segment in folder
        {
            path = path.join(segment);
        }
        candidates.insert(0, path);
    }
    if let Some(app_id) = locations.steam_app_id
    {
        let mut steam = steam_userdata_remote_candidates(app_id);
        steam.append(&mut candidates);
        candidates = steam;
    }
    // USERPROFILE\OneDrive and the OneDrive env var often resolve to the same
    // folder; deduplicate so the ambiguity check does not warn about one path
    // offered twice.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    candidates.retain(|path| {
        seen.insert(
            path.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase(),
        )
    });
    return candidates;
}

/// Steam cloud save folders for one app id: `<Steam>\userdata\<uid>\<app>\remote`.
/// Steam keeps userdata beside the client even when games live on other drives,
/// so the usual install locations are probed; only folders that exist are
/// returned.
fn steam_userdata_remote_candidates(app_id: &str) -> Vec<PathBuf>
{
    let mut paths = Vec::new();
    for client in super::steam::steam_client_roots()
    {
        let userdata = client.join("userdata");
        let Ok(entries) = fs::read_dir(&userdata) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if name.is_empty() || !name.chars().all(|character| character.is_ascii_digit())
            {
                continue;
            }
            let remote = entry.path().join(app_id).join("remote");
            if remote.is_dir()
            {
                paths.push(remote);
            }
        }
    }
    return paths;
}

/// Save slots under `root` (`GTASAsf*.b`), sorted by name.
pub(crate) fn scan_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut saves = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_save_slot_name(&name)
        {
            continue;
        }
        let path = entry.path();
        let metadata = entry.metadata()?;
        saves.push(SaveFile {
            slot: save_slot(&name),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.name.cmp(&right.name));
    return Ok(saves);
}
