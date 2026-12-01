use crate::prelude::*;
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TrashManifest
{
    version: u32,
    created_unix: u64,
    #[serde(default)]
    entries: Vec<TrashEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TrashBatch
{
    pub(crate) name: String,
    pub(crate) path: String,
    pub(crate) created_unix: u64,
    pub(crate) entries: Vec<TrashEntry>,
    pub(crate) bytes: u64,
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
        fs::rename(source, &destination)
            .with_context(|| format!("move {} to trash", source.display()))?;
        entries.push(TrashEntry {
            original: source.display().to_string(),
            trashed: relative,
            kind: kind.to_string(),
        });
    }
    let manifest = TrashManifest {
        version: 1,
        created_unix: unix_now(),
        entries,
    };
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize trash manifest: {err}")))?;
    write_text_atomic(&batch.join("manifest.json"), &format!("{text}\n"))?;
    return Ok(Some(batch));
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
        if source.is_dir()
        {
            copy_tree_contents(source, &destination)?;
        }
        else
        {
            fs::copy(source, &destination)
                .with_context(|| format!("copy {} to trash", source.display()))?;
        }
        entries.push(TrashEntry {
            original: source.display().to_string(),
            trashed: relative,
            kind: kind.to_string(),
        });
    }
    let manifest = TrashManifest {
        version: 1,
        created_unix: unix_now(),
        entries,
    };
    let text = serde_json::to_string_pretty(&manifest)
        .map_err(|err| AppError::Tool(format!("serialize trash manifest: {err}")))?;
    write_text_atomic(&batch.join("manifest.json"), &format!("{text}\n"))?;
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
        let Ok(text) = fs::read_to_string(path.join("manifest.json")) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<TrashManifest>(&text) else {
            continue;
        };
        let bytes = manifest
            .entries
            .iter()
            .map(|entry| path_size(&path.join(&entry.trashed)))
            .sum();
        batches.push(TrashBatch {
            name: entry.file_name().to_string_lossy().to_string(),
            path: path.display().to_string(),
            created_unix: manifest.created_unix,
            entries: manifest.entries,
            bytes,
        });
    }
    batches.sort_by(|left, right| right.created_unix.cmp(&left.created_unix));
    return Ok(batches);
}

/// Restore every entry in a batch. Refuses before moving anything if an
/// original path already exists and `force` is false.
pub(crate) fn restore_trash(game_root: &Path, batch_name: &str, force: bool) -> Result<usize, AppError>
{
    let batch = trash_root(game_root).join(batch_name);
    let manifest_path = batch.join("manifest.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read trash manifest {}", manifest_path.display()))?;
    let manifest: TrashManifest = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid trash manifest: {err}")))?;
    if !force
    {
        for entry in &manifest.entries
        {
            if Path::new(&entry.original).exists()
            {
                return Err(AppError::Usage(format!(
                    "cannot restore: {} already exists; move it aside or pass --force",
                    entry.original
                )));
            }
        }
    }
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
            // --force: the trashed copy wins; keep the current file beside it.
            let backup = destination.with_extension(format!(
                "replaced-{}",
                unix_now()
            ));
            fs::rename(&destination, &backup)?;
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

/// Permanently delete trash batches older than `older_than_days`. Returns
/// `(batches, bytes)` reclaimed.
pub(crate) fn empty_trash(game_root: &Path, older_than_days: Option<u64>) -> Result<(usize, u64), AppError>
{
    let mut batches = 0;
    let mut bytes = 0;
    let cutoff = older_than_days.map(|days| unix_now().saturating_sub(days * 24 * 60 * 60));
    for batch in list_trash(game_root)?
    {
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

        let restored = restore_trash(
            &root,
            batch.file_name().and_then(OsStr::to_str).expect("batch name"),
            false,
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
        assert!(restore_trash(&root, name, false).is_err());
        assert_eq!(fs::read(&victim).expect("read"), b"new");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
