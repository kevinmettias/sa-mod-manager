use crate::prelude::*;

/// A retention window is expressed in days.
const SECONDS_PER_DAY: u64 = 24 * 60 * 60;
use std::sync::atomic::{AtomicU64, Ordering};

static BATCH_COUNTER: AtomicU64 = AtomicU64::new(0);

fn batch_name() -> String
{
    let sequence = BATCH_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{}-{}-{sequence}", unix_now(), std::process::id());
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

pub(crate) fn trash_root(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("trash");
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
    for entry in &entries
    {
        let source = PathBuf::from(&entry.original);
        let destination = batch.join(&entry.trashed);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        fs::rename(&source, &destination)
            .with_context(|| format!("move {} to trash", source.display()))?;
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

fn write_trash_manifest(batch: &Path, manifest: &TrashManifest) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize trash manifest: {err}")))?;
    return write_text_atomic(&batch.join("manifest.json"), &format!("{text}\n"));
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
        let destination = PathBuf::from(&entry.original);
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
    let root = game_root
        .canonicalize()
        .with_context(|| format!("resolve game root {}", game_root.display()))?;
    for entry in &manifest.entries
    {
        let relative = Path::new(&entry.trashed);
        if relative.is_absolute()
            || relative
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir))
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
        let destination = PathBuf::from(&entry.original);
        let resolved = destination
            .canonicalize()
            .or_else(|_| {
                destination
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .canonicalize()
            })
            .unwrap_or_else(|_| destination.clone());
        if !resolved.starts_with(&root)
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
/// `(batches, bytes)` reclaimed.
pub(crate) fn empty_trash(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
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

/// Remove trash older than the retention window; used by `gc`.
pub(crate) fn prune_trash(game_root: &Path, retention_days: u64) -> Result<(usize, u64), AppError>
{
    return empty_trash(game_root, Some(retention_days));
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
        fs::create_dir_all(&root).expect("create fixture");
        let victim = root.join("victim");
        fs::create_dir_all(&victim).expect("create fixture");
        fs::write(victim.join("file.bin"), b"data").expect("write fixture");

        let batch = move_paths_to_trash(&root, "mods", std::slice::from_ref(&victim))
            .expect("trash move")
            .expect("a batch exists");
        assert!(!victim.exists());
        let batches = list_trash(&root).expect("list trash");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].entries.len(), 1);
        assert!(!batches[0].in_progress);

        let restored = restore_trash(
            &root,
            batch.file_name().and_then(OsStr::to_str).expect("batch name"),
            ForceMode::Unforced,
        )
        .expect("restore");
        assert_eq!(restored, 1);
        assert!(victim.join("file.bin").is_file());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restore_refuses_to_overwrite_without_force()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-guard-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"old").expect("write fixture");
        let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
            .expect("trash move")
            .expect("a batch exists");
        fs::write(&victim, b"new").expect("recreate fixture");
        let name = batch.file_name().and_then(OsStr::to_str).expect("batch name");
        assert!(restore_trash(&root, name, ForceMode::Unforced).is_err());
        assert_eq!(fs::read(&victim).expect("read"), b"new");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restore_refuses_a_damaged_trash_copy()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-damaged-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let victim = root.join("victim.txt");
        fs::write(&victim, b"original").expect("write fixture");
        let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
            .expect("trash move")
            .expect("a batch exists");
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(batch.join("manifest.json")).expect("read manifest"),
        )
        .expect("parse manifest");
        let trashed = manifest["entries"][0]["trashed"]
            .as_str()
            .expect("trashed path");
        fs::write(batch.join(trashed), b"damaged").expect("damage copy");
        let name = batch.file_name().and_then(OsStr::to_str).expect("batch name");
        let error = restore_trash(&root, name, ForceMode::Unforced).expect_err("damaged");
        assert!(format!("{error}").contains("damaged"), "{error}");
        assert!(!victim.exists());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn restore_refuses_a_path_that_escapes_the_batch_or_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-escape-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let batch = trash_root(&root).join("escape-batch");
        fs::create_dir_all(&batch).expect("create batch");
        fs::write(batch.join("payload"), b"x").expect("write payload");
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
            serde_json::to_string(&manifest).expect("serialize"),
        )
        .expect("write manifest");
        let error = restore_trash(&root, "escape-batch", ForceMode::Unforced).expect_err("escape");
        assert!(format!("{error}").contains("escapes"), "{error}");
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_interrupted_move_is_listed_restorable_and_never_emptied()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-interrupted-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let moved = root.join("moved.txt");
        let kept = root.join("kept.txt");
        fs::write(&kept, b"keep").expect("write fixture");
        let batch = trash_root(&root).join("interrupted-batch");
        fs::create_dir_all(batch.join("file")).expect("create fixture");
        fs::write(batch.join("file/0-moved.txt"), b"moved").expect("write fixture");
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
            serde_json::to_string_pretty(&manifest).expect("serialize"),
        )
        .expect("write manifest");

        let batches = list_trash(&root).expect("list trash");
        assert_eq!(batches.len(), 1);
        assert!(batches[0].in_progress);
        let (emptied, _) = empty_trash(&root, None).expect("empty trash");
        assert_eq!(emptied, 0, "an interrupted batch is never emptied");
        assert!(batch.exists());

        let restored = restore_trash(&root, "interrupted-batch", ForceMode::Unforced).expect("restore");
        assert_eq!(restored, 1, "only the moved path comes back");
        assert_eq!(fs::read(&moved).expect("read moved"), b"moved");
        assert_eq!(fs::read(&kept).expect("read kept"), b"keep");
        assert!(!batch.exists());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn pruning_a_kind_keeps_only_the_newest_batches()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-trash-kind-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        for (name, body) in [("first", b"first".as_slice()), ("second", b"second".as_slice())]
        {
            let path = root.join(name);
            fs::create_dir_all(&path).expect("create environment");
            fs::write(path.join("payload.bin"), body).expect("write environment");
            move_paths_to_trash(&root, "cow", &[path]).expect("move environment");
        }
        let before = list_trash(&root).expect("list trash");
        assert_eq!(before.len(), SAMPLE_BATCH_COUNT);
        let (removed, bytes) = prune_trash_kind(&root, "cow", 1).expect("prune");
        assert_eq!(removed, 1);
        assert!(bytes > 0);
        let after = list_trash(&root).expect("list trash");
        assert_eq!(after.len(), 1);
        assert!(!after[0].in_progress);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
