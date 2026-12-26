//! Taking a save snapshot: its manifest types, the copy into the backup folder, and reusing an unchanged automatic snapshot.

use crate::workspace::saves_reconstruction::{append_jsonl, provenance_path};
use super::super::save_sets::{FolderHolder, manifest_for_root};
use super::super::saves_reconstruction::snapshot_candidates_for_rules;
use std::sync::atomic::{AtomicU64, Ordering};
use super::{Serialize, Deserialize, log_warn, log_info, safe_name, Path, ResolvedSavePolicy, AppError, PathBuf, SaveBackupMode, fs, sha256_file, modified_unix, unix_now, ErrorContext, prune_snapshots, snapshot_recency, BTreeMap};

/// Distinguishes snapshots taken in the same second (for example the automatic
/// pre-restore safety snapshot and the snapshot it is restoring).
// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(super) fn snapshot_id(profile: &str, created_unix: u64) -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!(
        "save-{}-{created_unix}-{}-{sequence}",
        safe_name(profile),
        std::process::id()
    );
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
    /// Whose saves they were. Absent from snapshots taken before it was
    /// recorded, and when they were another install's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) saves_of: Option<SavesOf>,
}

/// Whose saves a snapshot has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SavesOf
{
    /// The player's own: no save set had them.
    Nobody,
    SaveSet(String),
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

pub(super) struct SnapshotCandidate
{
    pub(super) source: PathBuf,
    pub(super) relative: PathBuf,
    pub(super) name: String,
    pub(super) bytes: u64,
    pub(super) mtime_unix: u64,
    pub(super) sha256: String,
}

/// The live save files one snapshot takes, as the game's save rules named them.
pub(super) struct SnapshotFiles
{
    save_root: PathBuf,
    files: Vec<PathBuf>,
}

/// Ask the game's save rules which live files a snapshot takes. `None` when
/// snapshots are off or the game has no save folder yet.
pub(super) fn files_to_snapshot(policy: &ResolvedSavePolicy) -> Result<Option<SnapshotFiles>, AppError>
{
    if policy.mode == SaveBackupMode::Off
    {
        return Ok(None);
    }
    let Some(save_root) = policy.save_root.folder()? else {
        return Ok(None);
    };
    let files = snapshot_candidates_for_rules(save_root, policy.save_rules().as_ref())?;
    return Ok(Some(SnapshotFiles { save_root: save_root.to_path_buf(), files }));
}

pub(crate) fn snapshot_saves_keeping(
    request: SnapshotRequest<'_>,
) -> Result<Option<SaveSnapshot>, AppError>
{
    let Some(taken) = files_to_snapshot(request.policy)? else
    {
        return Ok(None);
    };
    return snapshot_files(request, &taken);
}

/// Copy the files `taken` lists into a timestamped snapshot directory.
pub(super) fn snapshot_files(
    request: SnapshotRequest<'_>,
    taken: &SnapshotFiles,
) -> Result<Option<SaveSnapshot>, AppError>
{
    let SnapshotRequest {
        game_root,
        profile_name,
        policy,
        reason,
        keep,
    } = request;
    let SnapshotFiles { save_root, files } = taken;
    if files.is_empty()
    {
        log_warn!("no save files found under {}", save_root.display());
        return Ok(None);
    }
    let mut candidates = Vec::new();
    for source in files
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
        let latest = SnapshotScope { backup_dir: &policy.backup_dir, profile: profile_name, save_root: Some(save_root) };
        if let Some(existing) = latest_snapshot_if_unchanged(&latest, &candidates)
            && (existing.saves_of.is_none() || existing.saves_of == saves_of_folder(game_root, save_root)?)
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
        save_root: Some(save_root.display().to_string()),
        saves_of: saves_of_folder(game_root, save_root)?,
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
    let retained = SnapshotScope { backup_dir: &policy.backup_dir, profile: profile_name, save_root: Some(save_root) };
    prune_snapshots(&retained, policy.retention, keep)?;
    log_info!("save snapshot: {}", directory.display());
    return Ok(Some(snapshot));
}

/// Whose saves the save folder has now: those of the session that is open in it,
/// or of the set that holds it.
fn saves_of_folder(game_root: &Path, save_root: &Path) -> Result<Option<SavesOf>, AppError>
{
    let is_here = |root: &str| -> bool {
        let same = |path: &Path| return fs::canonicalize(path).unwrap_or_else(|_| return path.to_path_buf());
        return same(Path::new(root)) == same(save_root);
    };
    if let Some(session) = crate::workspace::active_session(game_root)
        && session.roots.iter().any(|root| return is_here(&root.path))
    {
        return Ok(Some(SavesOf::SaveSet(session.save_set)));
    }
    let actual = manifest_for_root(game_root, save_root, "saves")?;
    return Ok(match FolderHolder::of_folder(game_root, save_root, &actual)
    {
        None => Some(SavesOf::Nobody),
        Some(set) if set.is(game_root, &set.name) => Some(SavesOf::SaveSet(set.name)),
        Some(_) => None,
    });
}

/// Snapshots taken automatically before a session; an identical one is reused
/// instead of consuming retention.
pub(super) fn is_automatic_snapshot_reason(reason: &str) -> bool
{
    return matches!(reason, "prepare-run" | "launch");
}

/// This profile's latest snapshot, when its files match the current saves by
/// name and content hash: an automatic snapshot then reuses it instead of
/// creating an identical one. Only the latest counts. An older snapshot with
/// the same saves (they went back to an earlier state) is the next one
/// retention removes, so reusing it would leave the state this session starts
/// from with the least protected backup.
pub(super) fn latest_snapshot_if_unchanged(
    scope: &SnapshotScope<'_>,
    candidates: &[SnapshotCandidate],
) -> Option<SaveSnapshot>
{
    let entries = fs::read_dir(scope.backup_dir).ok()?;
    let mut latest: Option<SaveSnapshot> = None;
    for entry in entries.flatten()
    {
        let manifest = entry.path().join("snapshot.json");
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        let Ok(snapshot) = serde_json::from_str::<SaveSnapshot>(&text) else {
            continue;
        };
        if !scope.is_holding(&snapshot) || !has_snapshot_directory(&snapshot)
        {
            continue;
        }
        // Ordered as retention orders them.
        let newer = latest.as_ref().is_none_or(|current| {
            return snapshot_recency(snapshot.created_unix, &snapshot.id)
                > snapshot_recency(current.created_unix, &current.id);
        });
        if newer
        {
            latest = Some(snapshot);
        }
    }
    return latest.filter(|snapshot| is_snapshot_covering_candidates(snapshot, candidates));
}

/// Whether a snapshot's files are still on disk (retention may have pruned it).
pub(super) fn has_snapshot_directory(snapshot: &SaveSnapshot) -> bool
{
    return Path::new(&snapshot.directory).is_dir();
}

pub(super) fn is_snapshot_covering_candidates(snapshot: &SaveSnapshot, candidates: &[SnapshotCandidate]) -> bool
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

pub(super) fn write_snapshot_manifest(snapshot: &SaveSnapshot) -> Result<(), AppError>
{
    let path = PathBuf::from(&snapshot.directory).join("snapshot.json");
    let mut text = serde_json::to_string_pretty(snapshot)
        .map_err(|err| AppError::Tool(format!("serialize save snapshot: {err}")))?;
    text.push('\n');
    fs::write(&path, text).with_context(|| format!("write {}", path.display()))?;
    return Ok(());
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
