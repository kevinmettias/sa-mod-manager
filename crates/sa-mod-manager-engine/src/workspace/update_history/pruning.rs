//! Pruning captured versions past the retention count, stale orphan directories and vanished entries.

use super::super::snapshot_age::{tree_bytes, is_tree_stale};
use std::time::Duration;
use super::{log_warn, Path, collect_files_recursive, fs, BTreeSet, state_directory, DryRun, AppError, read_index, versions_root, write_index, ModVersionEntry, PathBuf, ModVersionIndex};

pub(super) fn directory_bytes(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .unwrap_or_default()
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
}

/// Captured version keys still referenced by a retained update batch. Pruning
/// one of these would make a later batch rollback unavailable.
pub(super) fn protected_captured_keys(game_root: &Path, mod_id: &str) -> BTreeSet<String>
{
    let mut keys = BTreeSet::new();
    let batches = state_directory(game_root).join("update").join("batches");
    let Ok(entries) = fs::read_dir(&batches) else {
        return keys;
    };
    for entry in entries.flatten()
    {
        let Ok(text) = fs::read_to_string(entry.path()) else {
            continue;
        };
        let Ok(batch) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let Some(items) = batch.get("items").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for item in items
        {
            if item.get("mod_id").and_then(serde_json::Value::as_str) != Some(mod_id)
            {
                continue;
            }
            if let Some(key) = item.get("captured_key").and_then(serde_json::Value::as_str)
            {
                keys.insert(key.to_string());
            }
        }
    }
    return keys;
}

/// Keep the newest `keep` captured versions per mod; older version directories
/// go to the manager trash (never deleted outright). `dry_run` reports only.
/// A version directory with no index entry is an orphan after one day.
pub(super) const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) fn prune_versions(
    game_root: &Path,
    keep: usize,
    dry_run: DryRun,
) -> Result<(usize, u64), AppError>
{
    let dry_run = dry_run.is_check();
    let library = state_directory(game_root).join("library");
    let Ok(entries) = fs::read_dir(&library) else {
        return Ok((0, 0));
    };
    let mut removed = 0usize;
    let mut bytes = 0u64;
    for entry in entries.flatten()
    {
        let index_path = entry.path().join("versions").join("index.json");
        if !index_path.is_file()
        {
            continue;
        }
        let mod_id = entry.file_name().to_string_lossy().to_string();
        let mut index = read_index(game_root, &mod_id)?;
        let versions = versions_root(game_root, &mod_id);
        // A crash between moving a version directory to trash and rewriting
        // the index leaves an entry whose source is gone. Reconcile first, so
        // the listed history never promises a rollback target that cannot be
        // restored.
        let recorded = index.entries.len();
        index
            .entries
            .retain(|entry| versions.join(&entry.key).is_dir());
        let dropped = recorded.saturating_sub(index.entries.len());
        if dropped > 0
        {
            log_warn!(
                "dropped {dropped} version index entr(ies) whose directory is gone for {mod_id}"
            );
            write_index(game_root, &index)?;
        }
        // Directories with no index entry are captures interrupted before the
        // index update. Keep fresh ones for a live writer; trash old ones.
        let indexed: BTreeSet<String> = index
            .entries
            .iter()
            .map(|entry| entry.key.clone())
            .collect();
        let orphan_dirs = orphan_version_dirs(&versions, &indexed);
        for path in &orphan_dirs
        {
            bytes = bytes.saturating_add(tree_bytes(path));
        }
        if dry_run
        {
            removed = removed.saturating_add(orphan_dirs.len());
        }
        else
        {
            for path in orphan_dirs
            {
                super::super::trash::move_paths_to_trash(
                    game_root,
                    "update-version",
                    &[path],
                )?;
                removed = removed.saturating_add(1);
            }
        }
        let protected = protected_captured_keys(game_root, &mod_id);
        index.entries.sort_by_key(|entry| entry.captured_unix);
        let mut removable: Vec<&ModVersionEntry> = index
            .entries
            .iter()
            .filter(|entry| !protected.contains(&entry.key))
            .collect();
        let remove_count = removable.len().saturating_sub(keep);
        if remove_count == 0
        {
            continue;
        }
        // Sorted oldest first: everything but the newest `keep` goes.
        removable.truncate(remove_count);
        if dry_run
        {
            bytes = bytes.saturating_add(dry_run_removed_bytes(&versions, &removable));
            removed = removed.saturating_add(remove_count);
            continue;
        }
        let remove_keys: Vec<String> = removable
            .iter()
            .map(|entry| entry.key.clone())
            .collect();
        for key in remove_keys
        {
            remove_version_entry(
                game_root,
                VersionTarget {
                    versions: &versions,
                    key: &key,
                },
                &mut index,
                &mut bytes,
            )?;
            removed = removed.saturating_add(1);
        }
    }
    return Ok((removed, bytes));
}

/// Version directories the index no longer names and that have gone stale.
pub(super) fn orphan_version_dirs(versions: &Path, indexed: &BTreeSet<String>) -> Vec<PathBuf>
{
    let Ok(entries) = fs::read_dir(versions) else {
        return Vec::new();
    };
    let mut orphans = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_dir()
        {
            continue;
        }
        let key = entry.file_name().to_string_lossy().to_string();
        if indexed.contains(&key) || !is_tree_stale(&path, ORPHAN_AGE)
        {
            continue;
        }
        orphans.push(path);
    }
    return orphans;
}

/// The version store and key a removal targets.
pub(super) struct VersionTarget<'a>
{
    pub(super) versions: &'a Path,
    pub(super) key: &'a str,
}

/// The bytes a dry-run prune would free for the given entries.
pub(super) fn dry_run_removed_bytes(versions: &Path, entries: &[&ModVersionEntry]) -> u64
{
    let mut bytes = 0u64;
    for entry in entries
    {
        let directory = versions.join(&entry.key);
        if directory.exists()
        {
            bytes = bytes.saturating_add(directory_bytes(&directory));
        }
    }
    return bytes;
}

/// Trash one version directory and drop it from the index.
pub(super) fn remove_version_entry(
    game_root: &Path,
    target: VersionTarget<'_>,
    index: &mut ModVersionIndex,
    bytes: &mut u64,
) -> Result<(), AppError>
{
    let VersionTarget { versions, key } = target;
    let directory = versions.join(key);
    if directory.exists()
    {
        *bytes = bytes.saturating_add(directory_bytes(&directory));
        super::super::trash::move_paths_to_trash(game_root, "update-version", &[directory])?;
    }
    // Persist each removal: an interruption then loses at most the one entry,
    // and the reconcile above finishes it on the next run.
    index.entries.retain(|entry| entry.key != key);
    write_index(game_root, index)?;
    return Ok(());
}
