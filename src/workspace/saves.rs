use crate::prelude::*;

/// Snapshot retention defaults to ten and is bounded at one hundred.
const DEFAULT_SNAPSHOT_RETENTION: usize = 10;
const MAX_SNAPSHOT_RETENTION: usize = 100;
use crate::workspace::saves_reconstruction::{append_jsonl, provenance_path};
use super::saves_reconstruction::{is_save_slot_name, snapshot_candidates_for_adapter};
use std::sync::atomic::{AtomicU64, Ordering};

/// Distinguishes snapshots taken in the same second (for example the automatic
/// pre-restore safety snapshot and the snapshot it is restoring).
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

fn snapshot_id(profile: &str, created_unix: u64) -> String
{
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
    let backup_dir = policy
        .backup_dir
        .clone()
        .unwrap_or_else(|| state_directory(game_root).join("save-backups"));
    let retention = policy
        .retention
        .unwrap_or(DEFAULT_SNAPSHOT_RETENTION)
        .clamp(1, MAX_SNAPSHOT_RETENTION);
    return ResolvedSavePolicy {
        adapter,
        mode: policy.mode,
        save_root: policy.save_root.clone().or_else(|| {
            discover_save_root_for_variant(adapter, variant.as_deref(), None).ok()
        }),
        backup_dir,
        retention,
    };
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
    if policy.mode.is_none()
        && policy.save_root.is_none()
        && policy.backup_dir.is_none()
        && policy.retention.is_none()
    {
        profile.extra.remove("save_policy");
        return write_profile_json(game_root, &profile);
    }
    let mut object = serde_json::Map::new();
    if let Some(mode) = policy.mode
    {
        object.insert(
            "mode".to_string(),
            serde_json::Value::String(mode.label().to_string()),
        );
    }
    if let Some(root) = &policy.save_root
    {
        object.insert(
            "save_root".to_string(),
            serde_json::Value::String(root.display().to_string()),
        );
    }
    if let Some(dir) = &policy.backup_dir
    {
        object.insert(
            "backup_dir".to_string(),
            serde_json::Value::String(dir.display().to_string()),
        );
    }
    if let Some(retention) = policy.retention
    {
        object.insert(
            "retention".to_string(),
            serde_json::Value::Number(retention.into()),
        );
    }
    profile
        .extra
        .insert("save_policy".to_string(), serde_json::Value::Object(object));
    return write_profile_json(game_root, &profile);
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
        .map(|adapter| adapter.save_folder_prefers_eflc(variant))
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
    fn prefers(self) -> bool
    {
        return matches!(self, EflcPreference::Prefer);
    }
}

fn ordered_save_candidates(adapter: Option<GameAdapterId>, eflc: EflcPreference) -> Vec<PathBuf>
{
    let prefer_eflc = eflc.prefers();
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
    let locations = adapter
        .unwrap_or(GameAdapterId::GtaSa)
        .save_locations();
    let mut candidates = Vec::new();
    let profile = env::var_os("USERPROFILE").map(PathBuf::from);
    let mut add = |relative: &[&str]| {
        if let Some(profile) = &profile
        {
            let mut path = profile.join("OneDrive").join("Documents");
            for segment in relative
            {
                path = path.join(segment);
            }
            candidates.push(path);
            let mut path = profile.join("Documents");
            for segment in relative
            {
                path = path.join(segment);
            }
            candidates.push(path);
        }
        for key in ["OneDrive", "OneDriveConsumer"]
        {
            if let Some(root) = env::var_os(key)
            {
                let mut path = PathBuf::from(root).join("Documents");
                for segment in relative
                {
                    path = path.join(segment);
                }
                candidates.push(path);
            }
        }
    };
    for folder in locations.documents_folders
    {
        add(folder);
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
    for key in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432", "LOCALAPPDATA"]
    {
        let Some(root) = env::var_os(key) else {
            continue;
        };
        let userdata = PathBuf::from(root).join("Steam").join("userdata");
        let Ok(entries) = fs::read_dir(&userdata) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_digit())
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

pub(crate) fn scan_saves_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<SaveFile>, AppError>
{
    let kind = adapter
        .map(|adapter| adapter.save_scan_kind())
        .unwrap_or(crate::game::SaveScanKind::Generic);
    return match kind
    {
        crate::game::SaveScanKind::Star(prefix) => scan_rstar_saves(root, prefix),
        crate::game::SaveScanKind::SaintsRow2 => scan_saints_row2_saves(root),
        crate::game::SaveScanKind::SaintsRow3 => scan_saints_row3_saves(root),
        crate::game::SaveScanKind::Generic => scan_saves(root),
    };
}

/// Saints Row 3/Remastered saves are `*.sr3s_pc` (Remastered) or `*.sr3s`
/// files inside the Steam cloud `remote` folder.
fn scan_saints_row3_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".sr3s_pc") || lower.ends_with(".sr3s"))
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Saints Row 2 saves are `*.bbsave` files beside `profile.dat`/`settings.dat`
/// under `%LOCALAPPDATA%\THQ\Saints Row 2`.
fn scan_saints_row2_saves(root: &Path) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !name.to_ascii_lowercase().ends_with(".bbsave")
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: None,
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

/// Rockstar profile saves: `SGTA4xx` (GTA IV/EFLC) and `SGTA5xxx` (GTA V) live
/// under `Profiles/<id>/`, so the scan is recursive.
fn scan_rstar_saves(root: &Path, prefix: &str) -> Result<Vec<SaveFile>, AppError>
{
    let files = collect_files_recursive(root)?;
    let mut saves = Vec::new();
    for path in files
    {
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if !is_rstar_save_name(&name, prefix)
        {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        saves.push(SaveFile {
            slot: rstar_save_slot(&name, prefix),
            name,
            path: path.display().to_string(),
            size: metadata.len(),
            mtime_unix: modified_unix(&metadata),
        });
    }
    saves.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(saves);
}

fn is_rstar_save_name(name: &str, prefix: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with(prefix)
        && lower.len() > prefix.len()
        && lower[prefix.len()..].chars().all(|c| c.is_ascii_digit());
}

fn rstar_save_slot(name: &str, prefix: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix(prefix)?;
    return digits.parse::<u32>().ok();
}



fn save_slot(name: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix("gtasasf")?.strip_suffix(".b")?;
    return digits.parse::<u32>().ok();
}

fn modified_unix(metadata: &fs::Metadata) -> u64
{
    return metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

struct SnapshotCandidate
{
    source: PathBuf,
    relative: PathBuf,
    name: String,
    bytes: u64,
    mtime_unix: u64,
    sha256: String,
}

/// Snapshots taken automatically before a session; an identical one is reused
/// instead of consuming retention.
fn is_automatic_snapshot_reason(reason: &str) -> bool
{
    return matches!(reason, "prepare-run" | "launch");
}

/// The newest existing snapshot for this profile whose files match the current
/// saves by name and content hash. Used to reuse an automatic snapshot instead
/// of creating an identical one.
fn latest_snapshot_covering(
    backup_dir: &Path,
    profile: &str,
    candidates: &[SnapshotCandidate],
) -> Option<SaveSnapshot>
{
    let entries = fs::read_dir(backup_dir).ok()?;
    let mut best: Option<SaveSnapshot> = None;
    for entry in entries.flatten()
    {
        let manifest = entry.path().join("snapshot.json");
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(snapshot) = serde_json::from_str::<SaveSnapshot>(&text) else {
            continue;
        };
        if snapshot.profile != profile || !snapshot_directory_exists(&snapshot)
        {
            continue;
        }
        if !snapshot_covers_candidates(&snapshot, candidates)
        {
            continue;
        }
        let newer = best
            .as_ref()
            .map(|current| snapshot.created_unix >= current.created_unix)
            .unwrap_or(true);
        if newer
        {
            best = Some(snapshot);
        }
    }
    return best;
}

/// Whether a snapshot's files are still on disk (retention may have pruned it).
fn snapshot_directory_exists(snapshot: &SaveSnapshot) -> bool
{
    return Path::new(&snapshot.directory).is_dir();
}

fn snapshot_covers_candidates(snapshot: &SaveSnapshot, candidates: &[SnapshotCandidate]) -> bool
{
    if snapshot.files.len() != candidates.len()
    {
        return false;
    }
    let hashes: BTreeMap<&str, &str> = snapshot
        .files
        .iter()
        .map(|file| (file.name.as_str(), file.sha256.as_str()))
        .collect();
    return candidates.iter().all(|candidate| {
        hashes
            .get(candidate.name.as_str())
            .map(|sha256| *sha256 == candidate.sha256)
            .unwrap_or(false)
    });
}

/// Copy the save slots and settings files into a timestamped snapshot directory.
/// Never writes to the save directory. `Prompt` behaves as `Snapshot` for CLI and
/// background paths; an interactive UI should ask first.
pub(crate) fn snapshot_saves(
    game_root: &Path,
    profile_name: &str,
    policy: &ResolvedSavePolicy,
    reason: &str,
) -> Result<Option<SaveSnapshot>, AppError>
{
    return snapshot_saves_keeping(SnapshotRequest {
        game_root,
        profile_name,
        policy,
        reason,
        keep: None,
    });
}

/// [`snapshot_saves`], with `keep` naming a snapshot directory the retention
/// prune that follows must not remove: a restore reads from it after taking its
/// pre-restore safety snapshot.
/// One save snapshot request: the install and profile it belongs to, the
/// resolved policy, why it is taken, and a directory retention must keep.
pub(crate) struct SnapshotRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) policy: &'a ResolvedSavePolicy,
    pub(crate) reason: &'a str,
    pub(crate) keep: Option<&'a Path>,
}

pub(crate) fn snapshot_saves_keeping(
    request: SnapshotRequest<'_>,
) -> Result<Option<SaveSnapshot>, AppError>
{
    let SnapshotRequest {
        game_root,
        profile_name,
        policy,
        reason,
        keep,
    } = request;
    if policy.mode == SaveBackupMode::Off
    {
        return Ok(None);
    }
    let Some(save_root) = &policy.save_root else {
        return Ok(None);
    };
    let files = snapshot_candidates_for_adapter(save_root, policy.adapter)?;
    if files.is_empty()
    {
        log_warn!("no save files found under {}", save_root.display());
        return Ok(None);
    }
    let mut candidates = Vec::new();
    for source in &files
    {
        let relative = source.strip_prefix(save_root).unwrap_or(source);
        let metadata = fs::metadata(source)?;
        candidates.push(SnapshotCandidate {
            sha256: sha256_file(source)?,
            name: relative.to_string_lossy().replace('\\', "/"),
            bytes: metadata.len(),
            mtime_unix: modified_unix(&metadata),
            source: source.clone(),
            relative: relative.to_path_buf(),
        });
    }
    // An automatic snapshot taken for a launch must not be duplicated when the
    // saves have not changed since the latest one: repeated prepare-runs (probes,
    // a refused launch, a retry) would otherwise evict real snapshots by
    // retention without preserving anything new.
    if is_automatic_snapshot_reason(reason)
    {
        if let Some(existing) = latest_snapshot_covering(&policy.backup_dir, profile_name, &candidates)
        {
            log_info!(
                "save snapshot unchanged: {} (reusing)",
                existing.directory
            );
            return Ok(Some(existing));
        }
    }
    let created_unix = unix_now();
    let id = snapshot_id(profile_name, created_unix);
    let directory = policy.backup_dir.join(&id);
    fs::create_dir_all(&directory)?;
    let mut snapshot_files = Vec::new();
    let mut total_bytes = 0u64;
    for candidate in &candidates
    {
        let destination = directory.join(&candidate.relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&candidate.source, &destination).with_context(|| {
            format!(
                "snapshot {} to {}",
                candidate.source.display(),
                destination.display()
            )
        })?;
        total_bytes = total_bytes.saturating_add(candidate.bytes);
        snapshot_files.push(SnapshotFile {
            name: candidate.name.clone(),
            bytes: candidate.bytes,
            sha256: candidate.sha256.clone(),
            mtime_unix: candidate.mtime_unix,
        });
    }
    let snapshot = SaveSnapshot {
        version: 1,
        id,
        created_unix,
        profile: profile_name.to_string(),
        reason: reason.to_string(),
        directory: directory.display().to_string(),
        files: snapshot_files,
        total_bytes,
    };
    write_snapshot_manifest(&snapshot)?;
        let provenance_path_value = provenance_path(game_root, "saves.jsonl");
    append_jsonl(
        &provenance_path_value,
        &serde_json::json!({
            "version": 1,
            "kind": "snapshot",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "reason": snapshot.reason,
            "created_unix": snapshot.created_unix,
            "directory": snapshot.directory,
            "files": snapshot.files.len(),
            "bytes": snapshot.total_bytes,
        }),
    )?;
    prune_snapshots(&policy.backup_dir, profile_name, policy.retention, keep)?;
    log_info!("save snapshot: {}", directory.display());
    return Ok(Some(snapshot));
}




fn write_snapshot_manifest(snapshot: &SaveSnapshot) -> Result<(), AppError>
{
    let path = PathBuf::from(&snapshot.directory).join("snapshot.json");
    let mut text = serde_json::to_string_pretty(snapshot)
        .map_err(|err| AppError::Tool(format!("serialize save snapshot: {err}")))?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("write {}", path.display()))?;
    return Ok(());
}

/// Prune `profile`'s snapshots to the policy's retention.
pub(crate) fn prune_save_snapshots(
    policy: &ResolvedSavePolicy,
    profile: &str,
) -> Result<(), AppError>
{
    return prune_snapshots(&policy.backup_dir, profile, policy.retention, None);
}

/// Remove `profile`'s oldest snapshots beyond `retention`.
///
/// Retention is a profile's policy, so it counts and removes only that
/// profile's snapshots. Only a directory holding a readable `snapshot.json`
/// is a snapshot at all: the backup directory is user-configurable and can
/// hold the user's own folders, and a directory whose manifest cannot be read
/// is never presumed disposable. `keep` is excluded entirely: it is neither
/// counted nor removed.
fn prune_snapshots(
    root: &Path,
    profile: &str,
    retention: usize,
    keep: Option<&Path>,
) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(root) else {
        return Ok(());
    };
    let keep = keep.map(|path| fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()));
    let mut snapshots: Vec<(u64, String, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot = serde_json::from_str::<SaveSnapshot>(&text).ok()?;
            if snapshot.profile != profile
            {
                return None;
            }
            if let Some(keep) = &keep
            {
                let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if &canonical == keep
                {
                    return None;
                }
            }
            return Some((snapshot.created_unix, snapshot.id, path));
        })
        .collect();
    // Oldest first; the id breaks a same-second tie so the choice does not
    // depend on directory enumeration order.
    snapshots.sort();
    let remove_count = snapshots.len().saturating_sub(retention);
    for (_, _, path) in snapshots.into_iter().take(remove_count)
    {
        if let Err(err) = fs::remove_dir_all(&path)
        {
            log_warn!("could not prune save snapshot {}: {err}", path.display());
        }
    }
    return Ok(());
}

/// Record the saves whose mtimes fall inside a run, once per save+mtime. Called
/// after the game exits, before rollback.
pub(crate) fn observe_saves_for_journal(
    game_root: &Path,
    journal: &Path,
) -> Result<(), AppError>
{
    let text = read_capped(journal, MAX_CONTROL_FILE_BYTES).ok();
    let Some(text) = text else {
        return Ok(());
    };
    let profile = journal_value(&text, "profile=").unwrap_or_else(|| "unknown".to_string());
    let started = journal_value(&text, "created_unix=")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    let policy = resolve_save_policy(game_root, &profile, &SavePolicyOverrides::default());
    let Some(root) = policy.save_root else {
        return Ok(());
    };
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    let path = provenance_path(game_root, "saves.jsonl");
    let existing = fs::read_to_string(&path).unwrap_or_default();
    for save in saves
    {
        if save.mtime_unix < started
        {
            continue;
        }
        let key = format!("\"save\":\"{}\"", json_escape(&save.name));
        let marker = format!("\"mtime_unix\":{}", save.mtime_unix);
        if existing.contains(&key) && existing.contains(&marker)
        {
            continue;
        }
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "observed",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": journal.display().to_string(),
            }),
        )?;
    }
    return Ok(());
}

fn journal_value(text: &str, prefix: &str) -> Option<String>
{
    return text
        .lines()
        .find_map(|line| line.strip_prefix(prefix))
        .map(unescape_value);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the save history under judgment is what these name.
    const SAMPLE_SLOT: u32 = 2;
    const SAMPLE_COUNT: usize = 2;
    const SAMPLE_RETENTION: usize = 5;
    const SAMPLE_DEFAULT_RETENTION: usize = 10;
    const SAMPLE_SMALL_RETENTION: usize = 3;
    const SAMPLE_SMALL_RETENTION_U64: u64 = 3;
    const SAMPLE_THREE: usize = 3;
    /// Filesystem timestamps can be coarse; snapshots are spaced a second apart.
    const SNAPSHOT_MTIME_GAP_MS: u64 = 1100;
    use crate::workspace::saves_reconstruction::{
        list_save_snapshots, profile_for_save, record_current_saves, reconstruct_save,
        restore_save_snapshot,
    };

    #[test]
    fn scans_save_slots_and_ignores_other_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("GTASAsf2.b"), b"save")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(root.join("notes.txt"), b"x")
            .expect("the test fixture is created before this assertion reads it");

        let saves = scan_saves(&root).expect("scan the fixture");
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "GTASAsf2.b");
        assert_eq!(saves[0].slot, Some(SAMPLE_SLOT));

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }

    #[test]
    fn snapshots_are_copied_and_pruned_to_retention()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-snap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("the test fixture is created before this assertion reads it");
        fs::write(save_root.join("GTASAsf1.b"), b"slot one")
            .expect("the test fixture is created before this assertion reads it");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: 1,
        };

        let first = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot the fixture")
            .expect("a snapshot is expected");
        assert_eq!(first.files.len(), 1);
        assert!(PathBuf::from(&first.directory).join("snapshot.json").exists());
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS));
        let second = snapshot_saves(&root, "default", &policy, "test")
            .expect("snapshot again")
            .expect("a snapshot is expected");
        assert_ne!(first.id, second.id);
        assert!(!PathBuf::from(&first.directory).exists(), "retention keeps the newest");
        assert!(PathBuf::from(&second.directory).exists());
        let listed = list_save_snapshots(&backup_root);
        assert_eq!(listed.len(), 1, "retention leaves one snapshot to list");
        assert_eq!(listed[0].id, second.id);

        fs::remove_dir_all(&root).expect("remove the test fixture");
    }

    #[test]
    fn save_profile_record_and_reconstruction_are_labelled_inference()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reconstruct-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let provenance = state_directory(&root).join("provenance");
        fs::create_dir_all(&provenance).expect("create fixture");
        let archives = root.join("mods");
        fs::create_dir_all(&archives).expect("create fixture");
        fs::write(archives.join("old.zip"), b"zip").expect("write fixture");
        let now = unix_now();
        fs::write(
            provenance.join("saves.jsonl"),
            format!(
                "{{\"version\":1,\"save\":\"GTASAsf2.b\",\"mtime_unix\":{now},\"profile\":\"save-era\",\"journal\":\"run-x.journal\",\"snapshot\":null}}\n"
            ),
        )
        .expect("write fixture");

        let record = profile_for_save(&root, "GTASAsf2.b").expect("record matches");
        assert_eq!(record.profile, "save-era");

        let reconstruction = reconstruct_save(&root, "GTASAsf2.b", std::slice::from_ref(&archives))
            .expect("reconstruct");
        assert!(reconstruction.inference);
        assert_eq!(reconstruction.save_mtime_unix, now);
        assert!(
            reconstruction
                .candidates
                .iter()
                .any(|candidate| candidate.archive.ends_with("old.zip"))
        );
        assert!(
            reconstruction
                .candidates
                .iter()
                .all(|candidate| candidate.confidence == "high")
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn save_candidates_are_deduplicated()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaV), EflcPreference::Ignore);
        if candidates.is_empty()
        {
            return;
        }
        let mut unique: Vec<String> = candidates
            .iter()
            .map(|path| {
                path.to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase()
            })
            .collect();
        let total = unique.len();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), total, "duplicate candidate paths");
    }

    #[test]
    fn eflc_variant_prefers_the_eflc_save_folder()
    {
        let candidates = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Prefer);
        if candidates.is_empty()
        {
            // No USERPROFILE on this platform; nothing to order.
            return;
        }
        assert!(candidates[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with("eflc"));
        let default = ordered_save_candidates(Some(GameAdapterId::GtaIv), EflcPreference::Ignore);
        assert!(default[0]
            .to_string_lossy()
            .to_ascii_lowercase()
            .contains("gta iv"));
    }

    #[test]
    fn saints_row3_remastered_saves_are_found_in_steam_remote()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr3-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("sr3save_00.sr3s_pc"), b"one").expect("write fixture");
        fs::write(root.join("sr3save_01.sr3s_pc"), b"two").expect("write fixture");
        fs::write(root.join("savedir.sr3d_pc"), b"dir").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow3Remastered))
            .expect("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row2_bbsave_saves_are_found()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("_100.bbsave"), b"one").expect("write fixture");
        fs::write(root.join("_101.bbsave"), b"two").expect("write fixture");
        fs::write(root.join("settings.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::SaintsRow2))
            .expect("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        assert!(saves.iter().all(|save| save.slot.is_none()));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_v_saves_are_found_under_profiles()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = root.join("Profiles").join("abc123");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(profiles.join("SGTA50001"), b"save-one").expect("write fixture");
        fs::write(profiles.join("SGTA50002"), b"save-two").expect("write fixture");
        fs::write(profiles.join("cfg.dat"), b"settings").expect("write fixture");

        let saves = scan_saves_for_adapter(&root, Some(GameAdapterId::GtaV)).expect("scan");
        assert_eq!(saves.len(), SAMPLE_COUNT);
        assert_eq!(saves[0].slot, Some(1));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row3_snapshots_restore_remote_saves()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr3-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("remote");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("sr3save_00.sr3s_pc");
        fs::write(&save, b"save-data").expect("write fixture");
        fs::write(save_root.join("savedir.sr3d_pc"), b"dir").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow3Remastered),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a Saints Row 3 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "sr3save_00.sr3s_pc"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        let history = crate::workspace::saves_reconstruction::restore_history(&root);
        assert_eq!(history.len(), SAMPLE_COUNT);
        assert_eq!(history[0]["kind"], serde_json::json!("restore-started"));
        assert_eq!(history[1]["kind"], serde_json::json!("restored"));
        assert_eq!(history[0]["snapshot"], history[1]["snapshot"]);
        assert!(
            history[0]["safety_snapshot"].is_string(),
            "the pre-restore safety snapshot is recorded before copying"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn saints_row2_snapshots_restore_bbsave_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sr2-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("_100.bbsave");
        fs::write(&save, b"save-data").expect("write fixture");
        fs::write(save_root.join("settings.dat"), b"settings").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::SaintsRow2),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a Saints Row 2 snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "_100.bbsave"));
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "settings.dat"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_v_snapshots_restore_profile_subfolders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-v-snapshot-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let profile_dir = save_root.join("Profiles").join("abc123");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        let save = profile_dir.join("SGTA50015");
        fs::write(&save, b"save-data").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaV),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a GTA V snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/abc123/SGTA50015"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn gta_iv_snapshots_preserve_profile_subfolders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gta-iv-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let profile_dir = save_root.join("Profiles").join("ABC123");
        fs::create_dir_all(&profile_dir).expect("create fixture");
        let save = profile_dir.join("SGTA410");
        fs::write(&save, b"save-data").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: Some(GameAdapterId::GtaIv),
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: state_directory(&root).join("save-backups"),
            retention: SAMPLE_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a GTA IV snapshot exists");
        assert!(snapshot
            .files
            .iter()
            .any(|file| file.name == "Profiles/ABC123/SGTA410"));

        fs::write(&save, b"changed").expect("change save");
        restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced).expect("restore");
        assert_eq!(fs::read(&save).expect("read restored"), b"save-data");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restore_refuses_newer_saves_and_records_safety_snapshot()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-restore-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("GTASAsf1.b");
        fs::write(&save, b"original").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root.clone(),
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot exists");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS));
        fs::write(&save, b"newer").expect("write newer save");

        let refused = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Unforced)
            .expect_err("newer save is protected");
        assert!(refused.to_string().contains("newer"));

        let restored = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
            .expect("forced restore");
        assert_eq!(restored.restored, 1);
        assert!(restored.safety_snapshot.is_some());
        assert_eq!(fs::read(&save).expect("read restored"), b"original");
        assert!(state_directory(&root).join("provenance").join("restores.jsonl").is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn record_current_saves_makes_manual_launches_answerable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-record-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        fs::create_dir_all(&save_root).expect("create fixture");
        fs::write(save_root.join("GTASAsf2.b"), b"save").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Off,
            save_root: Some(save_root),
            backup_dir: root.join("backups"),
            retention: 1,
        };
        let recorded = record_current_saves(&root, "manual-profile", &policy)
            .expect("record saves");
        assert_eq!(recorded, 1);
        let record = profile_for_save(&root, "GTASAsf2.b").expect("record is found");
        assert_eq!(record.profile, "manual-profile");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn damaged_snapshot_is_refused_before_overwriting()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-damaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let save_root = root.join("saves");
        let backup_root = root.join("backups");
        fs::create_dir_all(&save_root).expect("create fixture");
        let save = save_root.join("GTASAsf1.b");
        fs::write(&save, b"original").expect("write fixture");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(save_root.clone()),
            backup_dir: backup_root,
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let snapshot = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot exists");
        let stored = PathBuf::from(&snapshot.directory).join("GTASAsf1.b");
        fs::write(&stored, b"tampered").expect("tamper fixture");
        fs::write(&save, b"live").expect("write live");

        let err = restore_save_snapshot(&root, &policy, &snapshot.id, ForceMode::Forced)
            .expect_err("damaged snapshot is refused")
            .to_string();
        assert!(err.contains("damaged"));
        assert_eq!(fs::read(&save).expect("read live"), b"live");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn profile_save_policy_round_trips_and_clears()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-save-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        write_profile_json(
            &root,
            &ProfileJson {
                name: "p".to_string(),
                ..Default::default()
            },
        )
        .expect("write profile");
        let overrides = SavePolicyOverrides {
            mode: Some(SaveBackupMode::Prompt),
            save_root: Some(PathBuf::from("S:/Saves")),
            backup_dir: Some(PathBuf::from("B:/Backups")),
            retention: Some(SAMPLE_SMALL_RETENTION),
        };
        set_profile_save_policy(&root, "p", &overrides).expect("set policy");
        let profile = load_profile_for_edit(&root, "p").expect("read profile");
        let policy = profile
            .extra
            .get("save_policy")
            .expect("save policy stored");
        assert_eq!(
            policy.get("mode").and_then(serde_json::Value::as_str),
            Some("prompt")
        );
        assert_eq!(
            policy.get("retention").and_then(serde_json::Value::as_u64),
            Some(SAMPLE_SMALL_RETENTION_U64)
        );
        set_profile_save_policy(&root, "p", &SavePolicyOverrides::default()).expect("clear");
        assert!(!load_profile_for_edit(&root, "p")
            .expect("read profile")
            .extra
            .contains_key("save_policy"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
    #[test]
    fn save_history_marks_pruned_snapshots_unavailable()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let present = root.join("present-snapshot");
        fs::create_dir_all(&present).expect("create fixture");
        let missing = root.join("pruned-snapshot");
        let path = provenance_path(&root, "saves.jsonl");
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "snapshot",
                "directory": present.display().to_string(),
            }),
        )
        .expect("append provenance");
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "snapshot",
                "directory": missing.display().to_string(),
            }),
        )
        .expect("append provenance");
        append_jsonl(
            &path,
            &serde_json::json!({"version": 1, "kind": "observed", "save": "GTASAsf1.b"}),
        )
        .expect("append provenance");
        let history = crate::workspace::saves_reconstruction::save_history(&root);
        assert_eq!(history.len(), SAMPLE_THREE);
        assert_eq!(history[0]["available"], serde_json::Value::Bool(true));
        assert_eq!(history[1]["available"], serde_json::Value::Bool(false));
        assert!(
            history[SAMPLE_COUNT].get("available").is_none(),
            "an observed save is not a snapshot"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
    fn snapshot_fixture(name: &str, retention: usize) -> (PathBuf, PathBuf, ResolvedSavePolicy)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-prune-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let saves = root.join("saves");
        fs::create_dir_all(&saves).expect("create fixture");
        fs::write(saves.join("GTASAsf1.b"), b"one").expect("write save");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(saves.clone()),
            backup_dir: root.join("backups"),
            retention,
        };
        return (root, saves, policy);
    }

    #[test]
    fn pruning_never_removes_a_directory_that_is_not_a_snapshot()
    {
        // The backup directory is user-configurable (config, environment,
        // --save-backup-dir, a profile policy); it can hold the user's own
        // folders, which carry no snapshot manifest.
        let (root, _saves, policy) = snapshot_fixture("foreign", 1);
        let own = policy.backup_dir.join("my-manual-backups");
        fs::create_dir_all(&own).expect("create user folder");
        fs::write(own.join("GTASAsf1.b"), b"hand copied").expect("write user file");

        snapshot_saves(&root, "p", &policy, "test").expect("snapshot").expect("a snapshot");
        snapshot_saves(&root, "p", &policy, "test").expect("snapshot").expect("a snapshot");

        assert_eq!(
            fs::read(own.join("GTASAsf1.b")).expect("the user's folder survives pruning"),
            b"hand copied"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn one_profiles_retention_does_not_prune_another_profiles_snapshots()
    {
        let (root, _saves, policy) = snapshot_fixture("profiles", 1);
        let other = snapshot_saves(&root, "other", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS));
        snapshot_saves(&root, "p", &policy, "test").expect("snapshot").expect("a snapshot");
        snapshot_saves(&root, "p", &policy, "test").expect("snapshot").expect("a snapshot");

        assert!(
            PathBuf::from(&other.directory).join("snapshot.json").is_file(),
            "profile `p` keeping one snapshot must not delete profile `other`'s only snapshot"
        );
        let own: Vec<_> = list_save_snapshots(&policy.backup_dir)
            .into_iter()
            .filter(|snapshot| snapshot.profile == "p")
            .collect();
        assert_eq!(own.len(), 1, "profile `p` is still pruned to its retention");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restoring_the_oldest_snapshot_at_full_retention_restores_it()
    {
        let (root, saves, policy) = snapshot_fixture("restore-oldest", SAMPLE_COUNT);
        let oldest = snapshot_saves(&root, "p", &policy, "test")
            .expect("snapshot")
            .expect("a snapshot");
        std::thread::sleep(std::time::Duration::from_millis(SNAPSHOT_MTIME_GAP_MS));
        fs::write(saves.join("GTASAsf1.b"), b"two").expect("write save");
        snapshot_saves(&root, "p", &policy, "test").expect("snapshot").expect("a snapshot");
        fs::write(saves.join("GTASAsf1.b"), b"live").expect("write save");

        // The pre-restore safety snapshot takes retention past its limit; the
        // snapshot being restored must not be the one pruned to make room.
        let restored = restore_save_snapshot(&root, &policy, &oldest.id, ForceMode::Forced)
            .expect("restore the oldest snapshot");
        assert_eq!(restored.restored, 1, "the snapshot's file is restored");
        assert_eq!(
            fs::read(saves.join("GTASAsf1.b")).expect("read restored save"),
            b"one"
        );
        assert!(
            PathBuf::from(&oldest.directory).join("snapshot.json").is_file(),
            "the snapshot the user restored from still exists"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_unchanged_automatic_snapshot_is_reused()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-reuse-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let saves = root.join("saves");
        fs::create_dir_all(&saves).expect("create fixture");
        fs::write(saves.join("GTASAsf1.b"), b"one").expect("write save");
        let policy = ResolvedSavePolicy {
            adapter: None,
            mode: SaveBackupMode::Snapshot,
            save_root: Some(saves.clone()),
            backup_dir: root.join("backups"),
            retention: SAMPLE_DEFAULT_RETENTION,
        };
        let first = snapshot_saves(&root, "p", &policy, "launch")
            .expect("snapshot")
            .expect("a snapshot");
        let second = snapshot_saves(&root, "p", &policy, "launch")
            .expect("snapshot")
            .expect("a snapshot");
        assert_eq!(
            first.id, second.id,
            "unchanged saves reuse the latest automatic snapshot"
        );
        let directories = fs::read_dir(&policy.backup_dir)
            .expect("read backups")
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().is_dir())
            .count();
        assert_eq!(directories, 1, "no duplicate snapshot directory is created");
        fs::write(saves.join("GTASAsf1.b"), b"two").expect("write save");
        let third = snapshot_saves(&root, "p", &policy, "prepare-run")
            .expect("snapshot")
            .expect("a snapshot");
        assert_ne!(third.id, first.id, "changed saves take a new snapshot");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
