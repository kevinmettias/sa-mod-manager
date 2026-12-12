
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
        && lower[prefix.len()..].chars().all(|character| character.is_ascii_digit());
}

fn rstar_save_slot(name: &str, prefix: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix(prefix)?;
    return digits.parse::<u32>().ok();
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



fn save_slot(name: &str) -> Option<u32>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix("gtasasf")?.strip_suffix(".b")?;
    return digits.parse::<u32>().ok();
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

struct SnapshotCandidate
{
    source: PathBuf,
    relative: PathBuf,
    name: String,
    bytes: u64,
    mtime_unix: u64,
    sha256: String,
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
        let latest = SnapshotScope { backup_dir: &policy.backup_dir, profile: profile_name, save_root: Some(save_root) };
        if let Some(existing) = latest_snapshot_if_unchanged(&latest, &candidates)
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

/// Snapshots taken automatically before a session; an identical one is reused
/// instead of consuming retention.
fn is_automatic_snapshot_reason(reason: &str) -> bool
{
    return matches!(reason, "prepare-run" | "launch");
}

/// This profile's latest snapshot, when its files match the current saves by
/// name and content hash: an automatic snapshot then reuses it instead of
/// creating an identical one. Only the latest counts. An older snapshot with
/// the same saves (they went back to an earlier state) is the next one
/// retention removes, so reusing it would leave the state this session starts
/// from with the least protected backup.
fn latest_snapshot_if_unchanged(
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
fn has_snapshot_directory(snapshot: &SaveSnapshot) -> bool
{
    return Path::new(&snapshot.directory).is_dir();
}

fn is_snapshot_covering_candidates(snapshot: &SaveSnapshot, candidates: &[SnapshotCandidate]) -> bool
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

fn write_snapshot_manifest(snapshot: &SaveSnapshot) -> Result<(), AppError>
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

/// Prune `profile`'s snapshots to the policy's retention.
pub(crate) fn prune_save_snapshots(
    policy: &ResolvedSavePolicy,
    profile: &str,
) -> Result<(), AppError>
{
    let scope = SnapshotScope { backup_dir: &policy.backup_dir, profile, save_root: policy.save_root.as_deref() };
    return prune_snapshots(&scope, policy.retention, None);
}




/// How recent a snapshot is: its creation second, then the process and
/// sequence that end its id (`save-<profile>-<unix>-<pid>-<seq>`) compared as
/// numbers, so within one second `-10` is newer than `-9`; the id itself last.
/// The order retention compares snapshots in: creation time, then the process
/// and sequence numbers the id was minted with, then the id itself.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct SnapshotRecency
{
    created_unix: u64,
    process: u64,
    sequence: u64,
    id: String,
}

fn snapshot_recency(created_unix: u64, id: &str) -> SnapshotRecency
{
    let mut tail = id.rsplit('-');
    let sequence = tail.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    let process = tail.next().and_then(|value| value.parse().ok()).unwrap_or(0);
    return SnapshotRecency {
        created_unix,
        process,
        sequence,
        id: id.to_string(),
    };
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

/// Remove `profile`'s oldest snapshots beyond `retention`.
///
/// Retention is a profile's policy, so it counts and removes only that
/// profile's snapshots of its save folder: a backup folder set in the
/// settings is shared by every game, each with a `default` profile. Only a directory holding a readable `snapshot.json`
/// is a snapshot at all: the backup directory is user-configurable and can
/// hold the user's own folders, and a directory whose manifest cannot be read
/// is never presumed disposable. `keep` is excluded entirely: it is neither
/// counted nor removed.
fn prune_snapshots(
    scope: &SnapshotScope<'_>,
    retention: usize,
    keep: Option<&Path>,
) -> Result<(), AppError>
{
    let Ok(entries) = fs::read_dir(scope.backup_dir) else {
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
            if !scope.is_holding(&snapshot)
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
    snapshots.sort_by_cached_key(|(created_unix, id, _)| snapshot_recency(*created_unix, id));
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
