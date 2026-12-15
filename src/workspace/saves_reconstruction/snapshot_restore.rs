//! Restoring a verified save snapshot into the save root behind a pre-restore safety snapshot.

use crate::workspace::saves::{SaveSnapshot, SnapshotRequest, snapshot_saves_keeping};
use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, ForceMode, Path,
    ResolvedSavePolicy, Serialize, copy_file_atomic, fs, read_capped,
    sha256_file, unix_now,
};
use super::{provenance_path, append_jsonl};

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
    let mut restored = 0usize;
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
        restored = restored.saturating_add(1);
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
