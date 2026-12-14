use crate::prelude::*;

/// A retention window is expressed in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
use std::sync::atomic::{AtomicU64, Ordering};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static BATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn trash_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("trash");
}

/// A file/folder moved out of the live state into the trash. `original` is
/// absolute; `trashed` is relative to the batch directory.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct TrashEntry
{
    pub(crate) original: String,
    pub(crate) trashed: String,
    pub(crate) kind: String,
    /// File entries carry their content hash so a damaged trash copy is
    /// refused instead of restored silently. Directories are tree entries and
    /// are not hashed here (environments can be tens of gigabytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TrashManifest
{
    version: u32,
    created_unix: u64,
    /// Written before the first path is moved and cleared after the last, so
    /// a crash mid-batch leaves a record of every path it planned to move.
    #[serde(default)]
    in_progress: bool,
    #[serde(default)]
    entries: Vec<TrashEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TrashBatch
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) created_unix: u64,
    /// The move never finished; the batch must not be emptied and is
    /// restorable with `trash restore`.
    pub(crate) in_progress: bool,
    pub(crate) entries: Vec<TrashEntry>,
    pub(crate) bytes: u64,
    /// A manifest that could not be read. Such a batch is never emptied or
    /// restored; it is reported so the user can inspect it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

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

fn move_into_batch(source: &Path, destination: &Path) -> Result<(), AppError>
{
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    fs::rename(source, destination).with_context(|| format!("move {} to trash", source.display()))?;
    return Ok(());
}

fn discard_unused_batch(batch: &Path)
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

pub(crate) fn list_trash(game_root: &Path) -> Result<Vec<TrashBatch>, AppError>
{
    let root = trash_root(game_root);
    let mut batches = Vec::new();
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(batches);
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let manifest = fs::read_to_string(path.join("manifest.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<TrashManifest>(&text).ok());
        let Some(manifest) = manifest else {
            batches.push(TrashBatch {
                name,
                path: path.display().to_string(),
                created_unix: 0,
                in_progress: true,
                entries: Vec::new(),
                bytes: 0,
                error: Some("trash manifest is missing or invalid".to_string()),
            });
            continue;
        };
        let bytes = manifest
            .entries
            .iter()
            .map(|entry| path_size(&path.join(&entry.trashed)))
            .sum();
        batches.push(TrashBatch {
            name,
            path: path.display().to_string(),
            created_unix: manifest.created_unix,
            in_progress: manifest.in_progress,
            entries: manifest.entries,
            bytes,
            error: None,
        });
    }
    batches.sort_by_key(|batch| std::cmp::Reverse(batch.created_unix));
    return Ok(batches);
}

/// Restore every entry in a batch. Refuses before moving anything if an
/// original path already exists and `force` is false.
pub(crate) fn restore_trash(
    game_root: &Path,
    batch_name: &str,
    force: ForceMode,
) -> Result<usize, AppError>
{
    let batch = trash_root(game_root).join(batch_name);
    let manifest_path = batch.join("manifest.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read trash manifest {}", manifest_path.display()))?;
    let manifest: TrashManifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid trash manifest: {err}")))?;
    preflight_trash_restore(game_root, &batch, &manifest, force)?;
    let mut restored = 0;
    for entry in &manifest.entries
    {
        let source = batch.join(&entry.trashed);
        if !source.exists()
        {
            continue;
        }
        let destination = restore_destination(game_root, &entry.original);
        if destination.exists()
        {
            // --force: the trashed copy wins. Move the live file into a
            // tracked trash batch instead of leaving an untracked sibling.
            crate::workspace::trash::move_paths_to_trash(
                game_root,
                "trash-replaced",
                std::slice::from_ref(&destination),
            )?;
        }
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&source, &destination)
            .with_context(|| format!("restore {}", destination.display()))?;
        restored += 1;
    }
    fs::remove_dir_all(&batch)
        .with_context(|| format!("remove restored trash batch {}", batch.display()))?;
    return Ok(restored);
}

fn preflight_trash_restore(
    game_root: &Path,
    batch: &Path,
    manifest: &TrashManifest,
    force: ForceMode,
) -> Result<(), AppError>
{
    let force = force.is_forced();
    for entry in &manifest.entries
    {
        let relative = Path::new(&entry.trashed);
        if !crate::reporting::is_contained_relative_path(&entry.trashed)
        {
            return Err(AppError::Usage(format!(
                "trash manifest path escapes the batch: {}",
                entry.trashed
            )));
        }
        let source = batch.join(relative);
        if !source.exists()
        {
            continue;
        }
        if let Some(expected) = entry.sha256.as_deref()
        {
            let actual = sha256_file(&source)?;
            if actual != expected
            {
                return Err(AppError::Usage(format!(
                    "trash copy of {} is damaged (expected {expected}, found {actual})",
                    entry.original
                )));
            }
        }
        let destination = restore_destination(game_root, &entry.original);
        // Resolved through its nearest existing folder: the entry, and even
        // the folder that held it, can be gone since it was trashed (a mod
        // removed after gc trashed its leftovers).
        if crate::parsing::ensure_destination_allowed(game_root, &destination).is_err()
        {
            return Err(AppError::Usage(format!(
                "trash manifest destination escapes the game root: {}",
                entry.original
            )));
        }
        if !force && destination.exists()
        {
            return Err(AppError::Usage(format!(
                "cannot restore: {} already exists; move it aside or pass --force",
                entry.original
            )));
        }
    }
    return Ok(());
}

/// Permanently delete trash batches older than `older_than_days`. Returns
/// `(batches, bytes)` reclaimed. Takes the run lock, so no caller (the command
/// line or the UI) empties the trash under a live run.
pub(crate) fn empty_trash(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
{
    let _run_lock = crate::planning::acquire_run_lock(game_root)?;
    return empty_trash_unlocked(game_root, older_than_days);
}

/// Remove trash older than the retention window; used by `gc`, which runs
/// under the run lock already.
pub(crate) fn prune_trash(game_root: &Path, retention_days: u64) -> Result<(usize, u64), AppError>
{
    return empty_trash_unlocked(game_root, Some(retention_days));
}

/// Keep only the newest `keep` complete batches of one kind and permanently
/// delete older ones. Used after a replacement environment verifies, so a
/// rebuild does not leave every previous environment in trash.
pub(crate) fn prune_trash_kind(
    game_root: &Path,
    kind: &str,
    keep: usize,
) -> Result<(usize, u64), AppError>
{
    let mut batches: Vec<TrashBatch> = list_trash(game_root)?
        .into_iter()
        .filter(|batch| {
            !batch.in_progress
                && batch.error.is_none()
                && batch.entries.iter().any(|entry| entry.kind == kind)
        })
        .collect();
    batches.sort_by(|left, right| {
        right
            .created_unix
            .cmp(&left.created_unix)
            .then_with(|| right.name.cmp(&left.name))
    });
    let mut removed = 0;
    let mut bytes = 0;
    for batch in batches.into_iter().skip(keep)
    {
        let path = PathBuf::from(&batch.path);
        bytes += batch.bytes;
        fs::remove_dir_all(&path)
            .with_context(|| format!("prune trash batch {}", path.display()))?;
        removed += 1;
    }
    return Ok((removed, bytes));
}

/// Where a trashed entry goes back to. A batch records each entry by its
/// absolute path, which names the old place once the game folder was moved,
/// renamed or copied. The batch lives in its game's state folder, so an entry
/// taken from a state folder goes back to the same place in this one.
fn restore_destination(game_root: &Path, original: &str) -> PathBuf
{
    let recorded = PathBuf::from(original);
    return crate::reporting::same_place_in_state(&recorded, &state_directory(game_root)).unwrap_or(recorded);
}

/// [`empty_trash`] for a caller that already holds the run lock (gc).
fn empty_trash_unlocked(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
{
    let mut batches = 0;
    let mut bytes = 0;
    let cutoff = older_than_days.map(|days| unix_now().saturating_sub(days * SECONDS_PER_DAY));
    for batch in list_trash(game_root)?
    {
        if batch.in_progress || batch.error.is_some()
        {
            // Incomplete or unreadable batches stay put for inspection.
            continue;
        }
        if let Some(cutoff) = cutoff
            && batch.created_unix > cutoff
        {
            continue;
        }
        let path = PathBuf::from(&batch.path);
        bytes += batch.bytes;
        fs::remove_dir_all(&path)
            .with_context(|| format!("empty trash batch {}", path.display()))?;
        batches += 1;
    }
    return Ok((batches, bytes));
}

fn batch_name() -> String
{
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = BATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{}-{}-{sequence}", unix_now(), std::process::id());
}

fn write_trash_manifest(batch: &Path, manifest: &TrashManifest) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize trash manifest: {err}")))?;
    return write_text_atomic(&batch.join("manifest.json"), &format!("{text}\n"));
}
