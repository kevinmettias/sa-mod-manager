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

fn path_size(path: &Path) -> u64
{
    return if path.is_file() {
        fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0)
    } else {
        collect_files_recursive(path)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| fs::metadata(file).ok())
                    .map(|metadata| metadata.len())
                    .sum()
            })
            .unwrap_or(0)
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the trash listing under judgment is what this names.
    const SAMPLE_BATCH_COUNT: usize = 2;

    #[test]
    fn moves_lists_and_restores_paths()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let victim = root.join("victim");
        fs::create_dir_all(&victim).fixture("create fixture");
        fs::write(victim.join("file.bin"), b"data").fixture("write fixture");

        let batch = move_paths_to_trash(&root, "mods", std::slice::from_ref(&victim))
            .fixture("trash move")
            .fixture("a batch exists");
        assert!(!victim.exists());
        let batches = list_trash(&root).fixture("list trash");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].entries.len(), 1);
        assert!(!batches[0].in_progress);

        let restored = restore_trash(
            &root,
            batch.file_name().and_then(OsStr::to_str).fixture("batch name"),
            ForceMode::Unforced,
        )
        .fixture("restore");
        assert_eq!(restored, 1);
        assert!(victim.join("file.bin").is_file());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restore_refuses_to_overwrite_without_force()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-guard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"old").fixture("write fixture");
        let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
            .fixture("trash move")
            .fixture("a batch exists");
        fs::write(&victim, b"new").fixture("recreate fixture");
        let name = batch.file_name().and_then(OsStr::to_str).fixture("batch name");
        assert!(restore_trash(&root, name, ForceMode::Unforced).is_err());
        assert_eq!(fs::read(&victim).fixture("read"), b"new");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restore_refuses_a_damaged_trash_copy()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-damaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"original").fixture("write fixture");
        let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
            .fixture("trash move")
            .fixture("a batch exists");
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(batch.join("manifest.json")).fixture("read manifest"),
        )
        .fixture("parse manifest");
        let trashed = manifest["entries"][0]["trashed"]
            .as_str()
            .fixture("trashed path");
        fs::write(batch.join(trashed), b"damaged").fixture("damage copy");
        let name = batch.file_name().and_then(OsStr::to_str).fixture("batch name");
        let error = restore_trash(&root, name, ForceMode::Unforced).expect_err("damaged");
        assert!(format!("{error}").contains("damaged"), "{error}");
        assert!(!victim.exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restore_recreates_a_folder_that_is_gone_since()
    {
        // gc trashes a mod's leftover `.replaced-source-*`; removing the mod
        // later takes its whole library folder. Restoring the gc batch then
        // found neither the entry nor its folder, compared the raw path with
        // the resolved game root (`\\?\` on Windows), and refused the
        // restore as escaping the game root.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-gone-parent-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let library = root.join(".sa-mod-manager").join("library").join("foo");
        let leftover = library.join(".replaced-source-foo-1");
        fs::create_dir_all(&leftover).fixture("create fixture");
        fs::write(leftover.join("file.bin"), b"data").fixture("write fixture");
        let batch = move_paths_to_trash(&root, "gc", std::slice::from_ref(&leftover))
            .fixture("trash move")
            .fixture("a batch exists");
        fs::remove_dir_all(&library).fixture("the mod's library folder goes");

        let restored = restore_trash(
            &root,
            batch.file_name().and_then(OsStr::to_str).fixture("batch name"),
            ForceMode::Unforced,
        )
        .fixture("restore into a folder that is gone");

        assert_eq!(restored, 1);
        assert!(leftover.join("file.bin").is_file());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn restore_refuses_a_path_that_escapes_the_batch_or_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let batch = trash_root(&root).join("escape-batch");
        fs::create_dir_all(&batch).fixture("create batch");
        fs::write(batch.join("payload"), b"x").fixture("write payload");
        let manifest = serde_json::json!({
            "version": 1,
            "created_unix": unix_now(),
            "in_progress": false,
            "entries": [{
                "original": root.join("safe.txt").display().to_string(),
                "trashed": "../payload",
                "kind": "file"
            }]
        });
        fs::write(
            batch.join("manifest.json"),
            serde_json::to_string(&manifest).fixture("serialize"),
        )
        .fixture("write manifest");
        let error = restore_trash(&root, "escape-batch", ForceMode::Unforced).expect_err("escape");
        assert!(format!("{error}").contains("escapes"), "{error}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_interrupted_move_is_listed_restorable_and_never_emptied()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-interrupted-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let moved = root.join("moved.txt");
        let kept = root.join("kept.txt");
        fs::write(&kept, b"keep").fixture("write fixture");
        let batch = trash_root(&root).join("interrupted-batch");
        fs::create_dir_all(batch.join("file")).fixture("create fixture");
        fs::write(batch.join("file/0-moved.txt"), b"moved").fixture("write fixture");
        let manifest = serde_json::json!({
            "version": 1,
            "created_unix": unix_now(),
            "in_progress": true,
            "entries": [
                {
                    "original": moved.display().to_string(),
                    "trashed": "file/0-moved.txt",
                    "kind": "file"
                },
                {
                    "original": kept.display().to_string(),
                    "trashed": "file/1-kept.txt",
                    "kind": "file"
                }
            ]
        });
        fs::write(
            batch.join("manifest.json"),
            serde_json::to_string_pretty(&manifest).fixture("serialize"),
        )
        .fixture("write manifest");

        let batches = list_trash(&root).fixture("list trash");
        assert_eq!(batches.len(), 1);
        assert!(batches[0].in_progress);
        let (emptied, _) = empty_trash(&root, None).fixture("empty trash");
        assert_eq!(emptied, 0, "an interrupted batch is never emptied");
        assert!(batch.exists());

        let restored = restore_trash(&root, "interrupted-batch", ForceMode::Unforced).fixture("restore");
        assert_eq!(restored, 1, "only the moved path comes back");
        assert_eq!(fs::read(&moved).fixture("read moved"), b"moved");
        assert_eq!(fs::read(&kept).fixture("read kept"), b"keep");
        assert!(!batch.exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// The two environment folders the fixture moves to the trash.
    const SAMPLE_ENVIRONMENT_BODIES: [(&str, &[u8]); 2] =
        [("first", b"first"), ("second", b"second")];

    #[test]
    fn pruning_a_kind_keeps_only_the_newest_batches()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-kind-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        for (name, body) in SAMPLE_ENVIRONMENT_BODIES
        {
            let path = root.join(name);
            fs::create_dir_all(&path).fixture("create environment");
            fs::write(path.join("payload.bin"), body).fixture("write environment");
            move_paths_to_trash(&root, "cow", &[path]).fixture("move environment");
        }
        let before = list_trash(&root).fixture("list trash");
        assert_eq!(before.len(), SAMPLE_BATCH_COUNT);
        let (removed, bytes) = prune_trash_kind(&root, "cow", 1).fixture("prune");
        assert_eq!(removed, 1);
        assert!(bytes > 0);
        let after = list_trash(&root).fixture("list trash");
        assert_eq!(after.len(), 1);
        assert!(!after[0].in_progress);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_trash_manifest_cannot_restore_a_file_from_outside_its_batch()
    {
        // A trashed path was refused only when absolute or holding `..`, and
        // restore moves that file into place. On Windows a path from the
        // drive root is neither, so a damaged or edited manifest moved a file
        // from anywhere on the drive into the game folder.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-outside-batch-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let batch = root.join("batch");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::create_dir_all(&batch).fixture("create fixture");
        let outside = root.join("outside.txt");
        fs::write(&outside, b"not trash").fixture("write fixture");
        let manifest = TrashManifest {
            version: 1,
            created_unix: 0,
            in_progress: false,
            entries: vec![TrashEntry {
                original: game_root.join("restored.txt").display().to_string(),
                trashed: escaping_name(&outside, "../"),
                kind: "file".to_string(),
                sha256: None,
                size: None,
            }],
        };

        let preflight = preflight_trash_restore(&game_root, &batch, &manifest, ForceMode::Unforced);
        assert!(preflight.is_err(), "{} is refused", manifest.entries[0].trashed);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// `outside`, named so that joining it onto a folder escapes that folder
    /// past a check for absolute paths and `..`: on Windows, from the drive
    /// root without its drive; elsewhere, where that form does not exist, with
    /// a `..` the old check also refused.
    fn escaping_name(outside: &Path, parent_hops: &str) -> String
    {
        let text = outside.display().to_string();
        return match text.find(':')
        {
            Some(colon) if cfg!(windows) => text[colon + 1..].to_string(),
            _ => format!("{parent_hops}{}", outside.file_name().fixture("file name").to_string_lossy()),
        };
    }

    #[test]
    fn emptying_the_trash_waits_for_a_live_run()
    {
        // The command line held the run lock to empty the trash, the UI did
        // not. Each operation now takes it itself, so neither can run under a
        // live run while gc, which already holds it, still prunes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-locked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"data").fixture("write fixture");
        move_paths_to_trash(&root, "mods", std::slice::from_ref(&victim)).fixture("trash");

        let live_run = crate::planning::acquire_run_lock(&root).fixture("a run is live");
        assert!(empty_trash(&root, None).is_err(), "emptying waits for the run");
        assert_eq!(list_trash(&root).fixture("list").len(), 1, "the batch is kept");
        drop(live_run);
        assert_eq!(empty_trash(&root, None).fixture("empty").0, 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_move_that_fails_before_anything_moved_leaves_no_batch()
    {
        // A move refused outright (the game holds the environment's files
        // open) left an interrupted batch recording a path that never moved,
        // which doctor then reported as half-trashed data to restore.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-unmoved-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(&state).fixture("create fixture");
        // The trash lives in the state folder, and no folder moves into itself.
        let moved = move_paths_to_trash(&root, "cow", std::slice::from_ref(&state));
        assert!(moved.is_err(), "the move is refused");
        assert!(state.is_dir(), "the folder stays where it was");
        assert!(
            list_trash(&root).fixture("list trash").is_empty(),
            "no batch records a path that never moved"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
#[cfg(test)]
mod moved_game_tests
{
    use super::*;

    #[test]
    fn a_batch_restores_into_the_game_folder_it_was_moved_to()
    {
        // A trash manifest records each entry by its absolute path. Once the
        // game folder was moved or renamed that path named the old place, and
        // restoring was refused as escaping the game root.
        let fixture = env::temp_dir().join(format!(
            "sa-mod-manager-trash-moved-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let before = fixture.join("Before");
        let profile = state_directory(&before).join("profiles").join("Main.json");
        fs::create_dir_all(profile.parent().fixture("profiles folder")).fixture("create fixture");
        fs::write(&profile, b"{}").fixture("write profile");
        let batch = move_paths_to_trash(&before, "profiles", std::slice::from_ref(&profile))
            .fixture("trash move")
            .fixture("a batch exists");
        let batch_name = batch.file_name().and_then(OsStr::to_str).fixture("batch name").to_string();
        let after = fixture.join("After");
        fs::rename(&before, &after).fixture("move the game folder");

        let restored = restore_trash(&after, &batch_name, ForceMode::Unforced).fixture("restore after the move");

        assert_eq!(restored, 1);
        assert!(state_directory(&after).join("profiles").join("Main.json").is_file());
        assert!(!before.exists(), "nothing is written to the old place");
        fs::remove_dir_all(&fixture).fixture("remove fixture");
    }
}
