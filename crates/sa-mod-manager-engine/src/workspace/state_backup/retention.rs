//! Pruning old snapshots, stores of games that no longer exist, and objects no snapshot references.

use super::{StateBackupTarget, AppError, list_state_backups, scope_root, fs, snapshot_directory, state_backup_base, Path, unix_now, read_manifest, BTreeSet};

/// Move the snapshots older than the newest `keep` complete ones into the
/// backup trash, and drop objects no remaining snapshot references. One that
/// was cut off goes with those of its age; one that cannot be read stays.
pub fn prune_state_backups(
    target: StateBackupTarget<'_>,
    keep: usize,
) -> Result<usize, AppError>
{
    let keep = keep.max(1);
    let mut complete = 0usize;
    let mut outdated = Vec::new();
    for entry in list_state_backups(target)?.into_iter().filter(|entry| return entry.error.is_none())
    {
        if complete >= keep
        {
            outdated.push(entry);
        }
        else if !entry.in_progress
        {
            complete = complete.saturating_add(1);
        }
    }
    if outdated.is_empty()
    {
        return Ok(0);
    }
    let scope = scope_root(target);
    let trash = scope.join("trash");
    fs::create_dir_all(&trash)?;
    let mut moved = 0usize;
    for entry in &outdated
    {
        let source = snapshot_directory(target, &entry.id);
        let destination = trash.join(&entry.id);
        if destination.exists()
        {
            let _ = fs::remove_dir_all(&destination);
        }
        fs::rename(&source, &destination)?;
        moved = moved.saturating_add(1);
    }
    gc_objects(target)?;
    return Ok(moved);
}

/// Move snapshot stores whose game root no longer exists into the backup
/// trash. Test fixtures and uninstalled games otherwise leave thousands of
/// tiny hash directories behind.
pub fn prune_orphan_state_backups() -> Result<usize, AppError>
{
    let base = state_backup_base();
    let games = base.join("games");
    let Ok(entries) = fs::read_dir(&games) else {
        return Ok(0);
    };
    let trash = base.join("trash").join("orphans");
    let mut moved = 0usize;
    for entry in entries.flatten()
    {
        if !entry.path().is_dir()
        {
            continue;
        }
        let root = manifest_game_root(&entry.path());
        let live = root
            .as_deref()
            .map(|root| Path::new(root).is_dir())
            .unwrap_or(false);
        if live
        {
            continue;
        }
        fs::create_dir_all(&trash)?;
        let name = entry.file_name().to_string_lossy().to_string();
        let destination = trash.join(format!("{name}-{}", unix_now()));
        fs::rename(entry.path(), destination)?;
        moved = moved.saturating_add(1);
    }
    return Ok(moved);
}

/// The game root recorded by any manifest inside a backup directory.
pub(super) fn manifest_game_root(directory: &Path) -> Option<String>
{
    let children = fs::read_dir(directory).ok()?;
    for child in children.flatten()
    {
        let Ok(manifest) = read_manifest(&child.path()) else {
            continue;
        };
        if manifest.game_root.is_some()
        {
            return manifest.game_root;
        }
    }
    return None;
}

pub(super) fn gc_objects(target: StateBackupTarget<'_>) -> Result<(), AppError>
{
    let root = scope_root(target);
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    if let Ok(entries) = fs::read_dir(&root)
    {
        for entry in entries.flatten()
        {
            if !entry.path().is_dir()
            {
                continue;
            }
            collect_referenced_hashes(&entry.path(), &mut referenced);
        }
    }
    let objects = root.join("objects");
    let Ok(entries) = fs::read_dir(&objects) else {
        return Ok(());
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !referenced.contains(&name)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    return Ok(());
}

/// Add the object hashes a backup manifest references.
pub(super) fn collect_referenced_hashes(directory: &Path, referenced: &mut BTreeSet<String>)
{
    let Ok(manifest) = read_manifest(directory) else {
        return;
    };
    for file in manifest.files
    {
        referenced.insert(
            file.sha256
                .trim_start_matches("sha256:")
                .to_ascii_lowercase(),
        );
    }
}
