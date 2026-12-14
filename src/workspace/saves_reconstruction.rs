use crate::workspace::saves::{SaveSnapshot, SnapshotRequest, snapshot_saves_keeping};
use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, ForceMode, OsStr, Path, PathBuf,
    ResolvedSavePolicy, Serialize,
    GameAdapterId, collect_files_recursive, copy_file_atomic, fs, read_capped, scan_saves_for_adapter,
    sha256_file, state_directory, unix_now, Write,
};

/// A recorded save→run provenance match.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveProfileRecord
{
    pub(crate) save: String,
    pub(crate) profile: String,
    pub(crate) journal: String,
    pub(crate) mtime_unix: u64,
    pub(crate) snapshot: Option<String>,
    pub(crate) mods_hash: Option<String>,
}

/// One archive whose modification time plausibly predates the save. This is
/// inference from timestamps, not a record of what the save actually saw.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReconstructionCandidate
{
    pub(crate) archive: String,
    pub(crate) modified_unix: u64,
    pub(crate) delta_seconds: u64,
    pub(crate) confidence: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveReconstruction
{
    pub(crate) save: String,
    pub(crate) save_mtime_unix: u64,
    pub(crate) known_profile: Option<SaveProfileRecord>,
    pub(crate) candidates: Vec<ReconstructionCandidate>,
    /// Always true: candidates are timestamp inference, never a saved record.
    pub(crate) inference: bool,
}

/// The provenance record for a save, newest match wins. `query` may be a save
/// file name, a path, or a recorded path suffix.
pub(crate) fn profile_for_save(game_root: &Path, query: &str) -> Option<SaveProfileRecord>
{
    let wanted = query.replace('\\', "/");
    let wanted_name = Path::new(&wanted)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(&wanted)
        .to_ascii_lowercase();
    let mut best: Option<SaveProfileRecord> = None;
    for value in save_history(game_root)
    {
        let Some(save) = value.get("save").and_then(serde_json::Value::as_str) else {
            continue;
        };
        let save_normalized = save.replace('\\', "/");
        let save_name = Path::new(&save_normalized)
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or(&save_normalized)
            .to_ascii_lowercase();
        if save_name != wanted_name && !save_normalized.ends_with(&wanted)
        {
            continue;
        }
        let record = SaveProfileRecord {
            save: save.to_string(),
            profile: value
                .get("profile")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            journal: value
                .get("journal")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string(),
            mtime_unix: value
                .get("mtime_unix")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0),
            snapshot: value
                .get("snapshot")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
            mods_hash: value
                .get("mods_hash")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string),
        };
        if best
            .as_ref()
            .map(|current| record.mtime_unix >= current.mtime_unix)
            .unwrap_or(true)
        {
            best = Some(record);
        }
    }
    return best;
}

/// Rank archives under `mod_roots` whose mtime is at or before the save's, by
/// closeness to the save time. Explicitly labeled inference.
pub(crate) fn reconstruct_save(
    game_root: &Path,
    query: &str,
    mod_roots: &[PathBuf],
) -> Result<SaveReconstruction, AppError>
{
    let known_profile = profile_for_save(game_root, query);
    let save_mtime = save_reference_mtime(query, known_profile.as_ref())?;
    let mut candidates = Vec::new();
    for root in mod_roots
    {
        let Ok(files) = collect_files_recursive(root) else {
            continue;
        };
        for file in files
        {
            let Some(extension) = file.extension().and_then(OsStr::to_str) else {
                continue;
            };
            if !matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "7z" | "rar" | "wrap"
            )
            {
                continue;
            }
            let Ok(metadata) = fs::metadata(&file) else {
                continue;
            };
            let modified_unix = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if modified_unix > save_mtime + RECONSTRUCT_FUTURE_SLACK_SECONDS
            {
                continue;
            }
            let delta_seconds = save_mtime.saturating_sub(modified_unix);
            candidates.push(ReconstructionCandidate {
                archive: file.display().to_string(),
                modified_unix,
                delta_seconds,
                confidence: reconstruction_confidence(delta_seconds).to_string(),
            });
        }
    }
    candidates.sort_by(|left, right| {
        left.delta_seconds
            .cmp(&right.delta_seconds)
            .then_with(|| left.archive.cmp(&right.archive))
    });
    candidates.truncate(RECONSTRUCT_MAX_CANDIDATES);
    return Ok(SaveReconstruction {
        save: query.to_string(),
        save_mtime_unix: save_mtime,
        known_profile,
        candidates,
        inference: true,
    });
}

const RECONSTRUCT_FUTURE_SLACK_SECONDS: u64 = 5 * 60;
const RECONSTRUCT_MAX_CANDIDATES: usize = 50;
const RECONSTRUCT_HIGH_SECONDS: u64 = 6 * 60 * 60;
const RECONSTRUCT_MEDIUM_SECONDS: u64 = 48 * 60 * 60;

fn save_reference_mtime(
    query: &str,
    known: Option<&SaveProfileRecord>,
) -> Result<u64, AppError>
{
    if let Ok(metadata) = fs::metadata(query)
        && metadata.is_file()
    {
        let modified = metadata
            .modified()
            .map_err(|err| AppError::Tool(format!("read save mtime: {err}")))?;
        return Ok(modified
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0));
    }
    if let Some(record) = known
        && record.mtime_unix > 0
    {
        return Ok(record.mtime_unix);
    }
    return Err(AppError::Usage(format!(
        "save `{query}` is neither a file nor a recorded save; pass the save file path"
    )));
}

fn reconstruction_confidence(delta_seconds: u64) -> &'static str
{
    if delta_seconds <= RECONSTRUCT_HIGH_SECONDS
    {
        return "high";
    }
    if delta_seconds <= RECONSTRUCT_MEDIUM_SECONDS
    {
        return "medium";
    }
    return "low";
}

/// A snapshot directory as listed in the UI/CLI.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveSnapshotSummary
{
    pub(crate) id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) directory: String,
}

/// Snapshots under `backup_dir`, newest first.
pub(crate) fn list_save_snapshots(backup_dir: &Path) -> Vec<SaveSnapshotSummary>
{
    let Ok(entries) = fs::read_dir(backup_dir) else {
        return Vec::new();
    };
    let mut snapshots: Vec<SaveSnapshotSummary> = entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let path = entry.path();
            let text = fs::read_to_string(path.join("snapshot.json")).ok()?;
            let snapshot: SaveSnapshot = serde_json::from_str(&text).ok()?;
            Some(SaveSnapshotSummary {
                id: snapshot.id,
                created_unix: snapshot.created_unix,
                profile: snapshot.profile,
                files: snapshot.files.len(),
                bytes: snapshot.total_bytes,
                directory: path.display().to_string(),
            })
        })
        .collect();
    snapshots.sort_by_key(|snapshot| std::cmp::Reverse(snapshot.created_unix));
    return snapshots;
}

/// Result of restoring one snapshot.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRestoreResult
{
    pub(crate) snapshot: String,
    pub(crate) restored: usize,
    pub(crate) safety_snapshot: Option<String>,
}

/// Restore a named snapshot (directory name or full path) into the save root.
/// Refuses when a live save is newer than the snapshot unless `force`.
pub(crate) fn restore_save_snapshot(
    game_root: &Path,
    policy: &ResolvedSavePolicy,
    selector: &str,
    force: ForceMode,
) -> Result<SaveRestoreResult, AppError>
{
    let force = force.is_forced();
    let Some(save_root) = &policy.save_root else {
        return Err(AppError::Usage(
            "no save root resolved; set save_root or pass --save-root".to_string(),
        ));
    };
    let path = Path::new(selector);
    let directory = if path.is_dir() {
        path.to_path_buf()
    } else {
        policy.backup_dir.join(selector)
    };
    let manifest_path = directory.join("snapshot.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read snapshot {}", manifest_path.display()))?;
    let snapshot: SaveSnapshot = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid snapshot manifest: {err}")))?;

    // Verify every snapshot file before changing anything: a corrupt or missing
    // snapshot must never partially overwrite the live saves.
    let mut damaged = Vec::new();
    for file in &snapshot.files
    {
        // The manifest names each file relative to the save folder; one that
        // leaves it (`..`, an absolute path, a drive) is not a save slot.
        if !crate::reporting::is_contained_relative_path(&file.name)
        {
            return Err(AppError::Usage(format!(
                "snapshot {} names a file outside the save folder: {}; refusing to restore",
                snapshot.id, file.name
            )));
        }
        let source = directory.join(&file.name);
        if !source.is_file()
        {
            damaged.push(format!("{} (missing)", file.name));
            continue;
        }
        let actual = sha256_file(&source)?;
        if !actual.eq_ignore_ascii_case(&file.sha256)
        {
            damaged.push(format!("{} (hash mismatch)", file.name));
        }
    }
    if !damaged.is_empty()
    {
        return Err(AppError::Tool(format!(
            "snapshot {} is damaged; refusing to restore: {}",
            snapshot.id,
            damaged.join(", ")
        )));
    }

    if !force
    {
        for file in &snapshot.files
        {
            let live = save_root.join(&file.name);
            let Ok(metadata) = fs::metadata(&live) else {
                continue;
            };
            let live_mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if live_mtime > snapshot.created_unix
            {
                return Err(AppError::Usage(format!(
                    "save `{}` is newer than snapshot {}; stop the game and pass --force to overwrite it",
                    file.name, snapshot.id
                )));
            }
        }
    }

    // Keep a safety copy of whatever is live right now before overwriting it.
    // Its retention prune must not remove the snapshot being restored.
    let safety = snapshot_saves_keeping(SnapshotRequest {
        game_root,
        profile_name: &snapshot.profile,
        policy,
        reason: "pre-restore",
        keep: Some(&directory),
    })
    .map_err(|err| err.context("create the pre-restore safety snapshot"))?
    .map(|snapshot| snapshot.id);
    // Record the intent before the first byte is copied: if the restore is
    // interrupted, the history still names the safety snapshot that holds the
    // pre-restore saves.
        let provenance_path_value_3 = provenance_path(game_root, "restores.jsonl");
    append_jsonl(
        &provenance_path_value_3,
        &serde_json::json!({
            "version": 1,
            "kind": "restore-started",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "files": snapshot.files.len(),
            "safety_snapshot": safety.clone(),
            "started_unix": unix_now(),
        }),
    )?;
    let mut restored = 0;
    for file in &snapshot.files
    {
        let source = directory.join(&file.name);
        // Every file was verified present above; one missing now was removed
        // underneath the restore. Reporting success with fewer files would
        // hide that the live saves are only partly restored.
        if !source.is_file()
        {
            return Err(AppError::Tool(format!(
                "snapshot file {} disappeared during the restore after {restored} file(s); the pre-restore saves are in safety snapshot {}",
                source.display(),
                safety.as_deref().unwrap_or("(none taken)")
            )));
        }
        let destination = save_root.join(&file.name);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&source, &destination).with_context(|| {
            format!(
                "restore {} to {}",
                source.display(),
                destination.display()
            )
        })?;
        restored += 1;
    }
        let provenance_path_value_2 = provenance_path(game_root, "restores.jsonl");
    append_jsonl(
        &provenance_path_value_2,
        &serde_json::json!({
            "version": 1,
            "kind": "restored",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "restored": restored,
            "safety_snapshot": safety,
            "restored_unix": unix_now(),
        }),
    )?;
    return Ok(SaveRestoreResult {
        snapshot: snapshot.id,
        restored,
        safety_snapshot: safety,
    });
}

/// Record the current save files for a profile without a run. This makes a
/// manual launch (followed by `saves record`) answerable by `profile-for-save`.
pub(crate) fn record_current_saves(
    game_root: &Path,
    profile: &str,
    policy: &ResolvedSavePolicy,
) -> Result<usize, AppError>
{
    let Some(save_root) = &policy.save_root else {
        return Err(AppError::Usage(
            "no save root resolved; set save_root or pass --save-root".to_string(),
        ));
    };
    let saves = scan_saves_for_adapter(save_root, policy.adapter)?;
    let path = provenance_path(game_root, "saves.jsonl");
    let mut recorded = 0;
    for save in saves
    {
        append_jsonl(
            &path,
            &serde_json::json!({
                "version": 1,
                "kind": "recorded",
                "save": save.name,
                "slot": save.slot,
                "size": save.size,
                "mtime_unix": save.mtime_unix,
                "profile": profile,
                "journal": "",
            }),
        )?;
        recorded += 1;
    }
    return Ok(recorded);
}

pub(crate) fn provenance_path(game_root: &Path, name: &str) -> PathBuf
{
    return state_directory(game_root).join("provenance").join(name);
}

pub(crate) fn append_jsonl(path: &Path, value: &serde_json::Value) -> Result<(), AppError>
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("open {}", path.display()))?;
    let line = serde_json::to_string(value)
        .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    return Ok(());
}

/// Read the provenance JSONL, newest last. Malformed lines are skipped. A
/// snapshot entry is annotated with `available`: retention prunes old snapshot
/// directories but the provenance log is append-only, so a listed snapshot may
/// no longer exist and must not look restorable.
pub(crate) fn save_history(game_root: &Path) -> Vec<serde_json::Value>
{
    let path = provenance_path(game_root, "saves.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    return text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|mut value| {
            annotate_snapshot_availability(&mut value);
            value
        })
        .collect();
}

fn annotate_snapshot_availability(value: &mut serde_json::Value)
{
    if value.get("kind").and_then(serde_json::Value::as_str) != Some("snapshot")
    {
        return;
    }
    let Some(directory) = value.get("directory").and_then(serde_json::Value::as_str) else {
        return;
    };
    let availability = if Path::new(directory).is_dir()
    {
        Availability::Present
    }
    else
    {
        Availability::Missing
    };
    insert_availability(value, availability);
}

/// Whether a save directory exists on disk.
enum Availability
{
    Present,
    Missing,
}

/// Record the availability flag on the entry object.
fn insert_availability(value: &mut serde_json::Value, availability: Availability)
{
    if let Some(object) = value.as_object_mut()
    {
        object.insert(
            "available".to_string(),
            serde_json::Value::Bool(matches!(availability, Availability::Present)),
        );
    }
}

/// Save-restore provenance, newest last. An entry recorded before kinds were
/// written (and carrying a `restored` count) is a completed restore.
pub(crate) fn restore_history(game_root: &Path) -> Vec<serde_json::Value>
{
    let path = provenance_path(game_root, "restores.jsonl");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    return text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .map(|mut value| {
            if value.get("kind").is_none()
            {
                if let Some(object) = value.as_object_mut()
                {
                    object.insert(
                        "kind".to_string(),
                        serde_json::Value::String("restored".to_string()),
                    );
                }
            }
            value
        })
        .collect();
}

pub(crate) fn snapshot_candidates_for_adapter(
    root: &Path,
    adapter: Option<GameAdapterId>,
) -> Result<Vec<PathBuf>, AppError>
{
    let kind = adapter
        .map(|adapter| adapter.save_snapshot_kind())
        .unwrap_or(crate::game::SaveSnapshotKind::Generic);
    return match kind
    {
        crate::game::SaveSnapshotKind::SaintsRow2 =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.ends_with(".bbsave") || name == "profile.dat" || name == "settings.dat"
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::SaintsRow3 =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    name.ends_with(".sr3s_pc") || name.ends_with(".sr3s")
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::RockstarProfile =>
        {
            let files = collect_files_recursive(root)?;
            Ok(files
                .into_iter()
                .filter(|path| {
                    // Normalize separators: Windows paths use backslashes, and
                    // the save folder is detected by its `Profiles/<id>` segment.
                    let lower = path
                        .to_string_lossy()
                        .replace('\\', "/")
                        .to_ascii_lowercase();
                    let name = path
                        .file_name()
                        .and_then(OsStr::to_str)
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    lower.contains("/profiles/") || name == "controlmap.dat"
                })
                .collect())
        }
        crate::game::SaveSnapshotKind::Generic => snapshot_candidates(root),
    };
}

fn snapshot_candidates(root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let entries = fs::read_dir(root)
        .with_context(|| format!("read save directory {}", root.display()))?;
    let mut files = Vec::new();
    for entry in entries
    {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        let selected = is_save_slot_name(&name)
            || lower == "gta_sa.set"
            || (lower.starts_with("gta_sa") && lower.ends_with(".set"))
            || (lower.starts_with("repairgtasaveextender") && lower.ends_with(".dat"));
        if selected && entry.metadata()?.is_file()
        {
            files.push(entry.path());
        }
    }
    files.sort();
    return Ok(files);
}

pub(crate) fn is_save_slot_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    return lower.starts_with("gtasasf") && lower.ends_with(".b");
}

#[cfg(test)]
mod restore_history_tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn a_legacy_restore_record_gains_a_kind()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-restore-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = provenance_path(&root, "restores.jsonl");
        fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
        // Recorded before kinds existed: the presence of `restored` marks it.
        fs::write(&path, "{\"version\":1,\"snapshot\":\"x\",\"restored\":1}\n")
            .fixture("write fixture");
        let history = restore_history(&root);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0]["kind"], serde_json::json!("restored"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
