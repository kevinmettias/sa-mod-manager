//! Creating trash batches: moving or copying paths into a new batch with its restore manifest.

use std::sync::atomic::{AtomicU64, Ordering};
use super::{log_warn, Path, PathBuf, AppError, trash_root, fs, unix_now, OsStr, sha256_file, TrashEntry, TrashManifest, ErrorContext, copy_tree_contents, copy_file_atomic, write_text_atomic};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static BATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Move paths into a new trash batch. Returns the batch directory, or `None`
/// when there was nothing to move. Paths are moved (not copied), so the live
/// location disappears immediately; a manifest preserves how to restore them.
pub(crate) fn move_paths_to_trash(
    game_root: &Path,
    kind: &str,
    paths: &[PathBuf],
) -> Result<Option<PathBuf>, AppError>
{
    let existing: Vec<&PathBuf> = paths.iter().filter(|path| path.exists()).collect();
    if existing.is_empty()
    {
        return Ok(None);
    }
    let batch = trash_root(game_root).join(batch_name());
    fs::create_dir_all(&batch)?;
    let created_unix = unix_now();
    let mut entries = Vec::new();
    for (index, source) in existing.into_iter().enumerate()
    {
        let name = source
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("item");
        let metadata = fs::metadata(source)?;
        let (sha256, size) = if metadata.is_file()
        {
            (Some(sha256_file(source)?), Some(metadata.len()))
        }
        else
        {
            (None, None)
        };
        entries.push(TrashEntry {
            original: source.display().to_string(),
            trashed: format!("{kind}/{index}-{name}"),
            kind: kind.to_string(),
            sha256,
            size,
        });
    }
    // Record every path before moving any: a crash mid-batch then leaves a
    // restorable manifest instead of files that vanished without a record.
    write_trash_manifest(
        &batch,
        &TrashManifest {
            version: 1,
            created_unix,
            in_progress: true,
            entries: entries.clone(),
        },
    )?;
    for (already_moved, entry) in entries.iter().enumerate()
    {
        let source = PathBuf::from(&entry.original);
        if let Err(err) = move_into_batch(&source, &batch.join(&entry.trashed))
        {
            // Nothing moved, so nothing is half-trashed: an interrupted
            // manifest would report a path still in place as one to restore.
            if already_moved == 0
            {
                discard_unused_batch(&batch);
            }
            return Err(err);
        }
    }
    write_trash_manifest(
        &batch,
        &TrashManifest {
            version: 1,
            created_unix,
            in_progress: false,
            entries,
        },
    )?;
    return Ok(Some(batch));
}

pub(super) fn move_into_batch(source: &Path, destination: &Path) -> Result<(), AppError>
{
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, destination).with_context(|| format!("move {} to trash", source.display()))?;
    return Ok(());
}

pub(super) fn discard_unused_batch(batch: &Path)
{
    if let Err(err) = fs::remove_dir_all(batch)
    {
        log_warn!("could not remove the unused trash batch {}: {err}", batch.display());
    }
}

/// Copy paths into a new trash batch, leaving the originals in place. Used when
/// the live file is about to be rewritten (for example a profile JSON) and the
/// original should remain recoverable.
pub(crate) fn copy_paths_to_trash(
    game_root: &Path,
    kind: &str,
    paths: &[PathBuf],
) -> Result<Option<PathBuf>, AppError>
{
    let existing: Vec<&PathBuf> = paths.iter().filter(|path| path.exists()).collect();
    if existing.is_empty()
    {
        return Ok(None);
    }
    let batch = trash_root(game_root).join(batch_name());
    fs::create_dir_all(&batch)?;
    let mut entries = Vec::new();
    for (index, source) in existing.into_iter().enumerate()
    {
        let name = source
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("item");
        let relative = format!("{kind}/{index}-{name}");
        let destination = batch.join(&relative);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let metadata = fs::metadata(source)?;
        let (sha256, size) = if metadata.is_file()
        {
            (Some(sha256_file(source)?), Some(metadata.len()))
        }
        else
        {
            (None, None)
        };
        if source.is_dir()
        {
            copy_tree_contents(source, &destination)?;
        }
        else
        {
            copy_file_atomic(source, &destination)
                .with_context(|| format!("copy {} to trash", source.display()))?;
            if let Some(expected) = sha256.as_deref()
                && sha256_file(&destination)? != expected
            {
                return Err(AppError::Tool(format!(
                    "trash copy of {} does not match its source hash",
                    source.display()
                )));
            }
        }
        entries.push(TrashEntry {
            original: source.display().to_string(),
            trashed: relative,
            kind: kind.to_string(),
            sha256,
            size,
        });
    }
    // A copy batch keeps every original in place; it is complete once the
    // copies are written, and must never be restorable from a partial copy.
    let manifest = TrashManifest {
        version: 1,
        created_unix: unix_now(),
        in_progress: false,
        entries,
    };
    write_trash_manifest(&batch, &manifest)?;
    return Ok(Some(batch));
}

pub(super) fn batch_name() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = BATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{}-{}-{sequence}", unix_now(), std::process::id());
}

pub(super) fn write_trash_manifest(batch: &Path, manifest: &TrashManifest) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize trash manifest: {err}")))?;
    return write_text_atomic(&batch.join("manifest.json"), &format!("{text}\n"));
}
