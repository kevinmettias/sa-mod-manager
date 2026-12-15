//! Pruning save objects and orphan revision directories that no set index references.

use super::super::snapshot_age::{tree_bytes, is_tree_stale};
use super::{Serialize, Path, DryRun, AppError, BTreeSet, fs, save_sets_root, OsStr, read_capped, MAX_CONTROL_FILE_BYTES, SaveSetIndex, save_objects_root, Duration, PathBuf, safe_name};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveObjectGcReport
{
    pub(crate) objects: usize,
    pub(crate) bytes: u64,
    pub(crate) removed: usize,
    /// Revision directories with no entry in the set index (for example a
    /// capture interrupted before the index update).
    #[serde(default)]
    pub(crate) orphan_revisions: usize,
    pub(crate) dry_run: bool,
}

/// Remove objects no revision references, moving them to the manager trash.
pub(crate) fn prune_save_objects(
    game_root: &Path,
    dry_run: DryRun,
) -> Result<SaveObjectGcReport, AppError>
{
    let dry_run = dry_run.is_check();
    let mut used = BTreeSet::new();
    let mut orphan_revisions = Vec::new();
    if let Ok(entries) = fs::read_dir(save_sets_root(game_root))
    {
        for entry in entries.flatten()
        {
            let path = entry.path();
            if !path.is_dir()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                || path.file_name().and_then(OsStr::to_str) == Some("objects")
            {
                continue;
            }
            let index_path = path.join("index.json");
            let text = read_capped(&index_path, MAX_CONTROL_FILE_BYTES).map_err(|err| {
                AppError::Usage(format!(
                    "save set {} has an unreadable index; object GC refused: {err}",
                    path.display()
                ))
            })?;
            let index = serde_json::from_str::<SaveSetIndex>(&text).map_err(|err| {
                AppError::Usage(format!(
                    "save set {} has an invalid index; object GC refused: {err}",
                    path.display()
                ))
            })?;
            let indexed: BTreeSet<String> = index
                .revisions
                .iter()
                .map(|revision| revision.id.clone())
                .collect();
            collect_set_object_usage(
                SetObjectUsage {
                    set_path: &path,
                    index: &index,
                    indexed: &indexed,
                },
                &mut used,
                &mut orphan_revisions,
            );
        }
    }
    let objects_root = save_objects_root(game_root);
    let unused_objects = collect_unused_objects(&objects_root, &used);
    let objects = unused_objects.count;
    let mut bytes = unused_objects.bytes;
    let unused = unused_objects.paths;
    let orphan_bytes: u64 = orphan_revisions
        .iter()
        .map(|path| tree_bytes(path))
        .sum();
    bytes = bytes.saturating_add(orphan_bytes);
    let removed = if dry_run || unused.is_empty()
    {
        0
    }
    else
    {
        super::super::trash::move_paths_to_trash(game_root, "save-objects", &unused)?;
        unused.len()
    };
    let orphan_revisions_removed = if dry_run || orphan_revisions.is_empty()
    {
        0
    }
    else
    {
        let count = orphan_revisions.len();
        super::super::trash::move_paths_to_trash(game_root, "save-revisions", &orphan_revisions)?;
        count
    };
    return Ok(SaveObjectGcReport {
        objects,
        bytes,
        removed,
        orphan_revisions: orphan_revisions_removed,
        dry_run,
    });
}

/// Record the object hashes one save set uses and its stale orphan revisions.
/// A save-set object or revision directory is an orphan after one day.
pub(super) const ORPHAN_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// One save set's index and the object/revision state being collected.
pub(super) struct SetObjectUsage<'a>
{
    pub(super) set_path: &'a Path,
    pub(super) index: &'a SaveSetIndex,
    pub(super) indexed: &'a BTreeSet<String>,
}

pub(super) fn collect_set_object_usage(
    set: SetObjectUsage<'_>,
    used: &mut BTreeSet<String>,
    orphan_revisions: &mut Vec<PathBuf>,
)
{
    let SetObjectUsage {
        set_path,
        index,
        indexed,
    } = set;
    for revision in &index.revisions
    {
        for manifest in &revision.roots
        {
            for file in &manifest.files
            {
                // Object file names are `safe_name(sha256)`.
                used.insert(safe_name(&file.sha256));
            }
        }
    }
    // A revision directory without an index entry was written by an
    // interrupted capture. Keep fresh ones for a live writer.
    let Ok(revision_dirs) = fs::read_dir(set_path.join("revisions")) else {
        return;
    };
    for revision_dir in revision_dirs.flatten()
    {
        let revision_path = revision_dir.path();
        let name = revision_dir.file_name().to_string_lossy().to_string();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if revision_path.is_dir()
            && !indexed.contains(&name)
            && is_tree_stale(&revision_path, ORPHAN_AGE)
        {
            orphan_revisions.push(revision_path);
        }
    }
}

/// The unused, stale object files under the save object store.
pub(super) struct UnusedObjects
{
    pub(super) count: usize,
    pub(super) bytes: u64,
    pub(super) paths: Vec<PathBuf>,
}

pub(super) fn collect_unused_objects(
    objects_root: &Path,
    used: &BTreeSet<String>,
) -> UnusedObjects
{
    let mut objects = 0usize;
    let mut bytes = 0u64;
    let mut unused = Vec::new();
    let Ok(entries) = fs::read_dir(objects_root) else {
        return UnusedObjects { count: objects, bytes, paths: unused };
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        objects = objects.saturating_add(1);
        let name = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_string();
        if used.contains(&name)
        {
            continue;
        }
        // A capture stores its objects before its revision reaches the index;
        // a fresh object may belong to a live writer.
        if !is_tree_stale(&path, ORPHAN_AGE)
        {
            continue;
        }
        bytes = bytes.saturating_add(fs::metadata(&path).map_or(0, |metadata| metadata.len()));
        unused.push(path);
    }
    return UnusedObjects { count: objects, bytes, paths: unused };
}
