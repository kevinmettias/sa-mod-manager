
fn apply_rollback_actions(
    game_root: &Path,
    rollback: &RollbackJournal,
    skipped: &KeptDestinations,
) -> Result<(), AppError>
{
    for action in rollback.actions.iter().rev()
    {
        match action
        {
            RollbackAction::Backup(index) => {
                let entry = &rollback.backups[*index];
                if skipped.has_identity(&entry.dest)
                {
                    continue;
                }
                restore_backup_file(game_root, entry)?
            }
            RollbackAction::NewFile(index) => {
                let entry = &rollback.new_files[*index];
                if skipped.has_identity(&entry.dest)
                {
                    continue;
                }
                remove_new_file(
                    game_root,
                    entry,
                    if rollback.directories_journaled
                    {
                        EmptyParents::Keep
                    }
                    else
                    {
                        EmptyParents::Prune
                    },
                )?
            }
        }
    }
    return Ok(());
}

fn restore_backup_file(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
{
    restore_backup_bytes(game_root, backup)?;
    // The original's read-only attribute (a config kept from being rewritten)
    // goes back with its bytes; the run cleared it to replace the file.
    if backup.read_only
    {
        sa_mod_manager_file_system::mark_read_only(&backup.dest)
            .with_context(|| format!("mark {} read-only again", backup.dest.display()))?;
    }
    return Ok(());
}

fn restore_backup_bytes(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
{
    ensure_destination_allowed(game_root, &backup.dest)?;
    ensure_backup_allowed(game_root, &backup.backup)?;
    if destination_already_matches_backup(&backup.dest, backup.backup_hash.as_deref())?
    {
        log_debug!("skipped restore (original already in place): {}", backup.dest.display());
        return Ok(());
    }
    if let Some(parent) = backup.dest.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create directory {}", parent.display()))?;
    }
    ensure_backup_hash_matches(&backup.backup, backup.backup_hash.as_deref())?;
    // A run replaces a read-only destination; its rollback must too, or a
    // file marked read-only since (a config kept from being rewritten) holds
    // the run in place.
    sa_mod_manager_file_system::clear_read_only(&backup.dest)
        .with_context(|| format!("make {} writable", backup.dest.display()))?;
    copy_file_atomic(&backup.backup, &backup.dest).with_context(|| {
        format!(
            "restore {} from backup {}",
            backup.dest.display(),
            backup.backup.display()
        )
    })?;
    if let Some(expected) = backup.backup_hash.as_deref()
    {
        let actual = file_hash(&backup.dest)?;
        if actual != expected
        {
            return Err(AppError::Tool(format!(
                "restored {} does not match its backup hash (expected {expected}, found {actual})",
                backup.dest.display()
            )));
        }
    }
    log_debug!("restored: {}", backup.dest.display());
    return Ok(());
}

fn ensure_backup_allowed(game_root: &Path, backup: &Path) -> Result<(), AppError>
{
    let backups_root = state_directory(game_root).join("backups");
    let root = backups_root
        .canonicalize()
        .with_context(|| format!("resolve backups directory {}", backups_root.display()))?;
    let parent = backup
        .parent()
        .ok_or_else(|| AppError::Usage(format!("backup has no parent: {}", backup.display())))?;
    let existing_parent = nearest_existing_parent(parent)?;
    let backup_parent = existing_parent
        .canonicalize()
        .with_context(|| format!("resolve backup parent {}", existing_parent.display()))?;
    return if backup_parent.starts_with(&root)
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            "backup must be under manager backups: {}",
            backups_root.display()
        )))
    };
}

fn nearest_existing_parent(path: &Path) -> Result<PathBuf, AppError>
{
    let mut current = path.to_path_buf();
    while !current.exists()
    {
        if !current.pop()
        {
            return Err(AppError::Usage(format!(
                "no existing parent for {}",
                path.display()
            )));
        }
    }
    return Ok(current);
}

/// Whether removing a file also prunes the directories left empty.
#[derive(Clone, Copy)]
enum EmptyParents
{
    Prune,
    Keep,
}

impl EmptyParents
{
    fn is_pruning(self) -> bool
    {
        return matches!(self, EmptyParents::Prune);
    }
}

fn ensure_backup_hash_matches(backup: &Path, expected: Option<&str>) -> Result<(), AppError>
{
    let Some(expected) = expected else {
        return Ok(());
    };
    let actual = file_hash(backup)?;
    if actual != expected
    {
        return Err(AppError::Usage(format!(
            "backup hash mismatch for rollback: {} (expected {expected}, found {actual})",
            backup.display()
        )));
    }
    return Ok(());
}

fn remove_new_file(
    game_root: &Path,
    new_file: &NewFileEntry,
    empty_parents: EmptyParents,
) -> Result<(), AppError>
{
    ensure_destination_allowed(game_root, &new_file.dest)?;
    if new_file.dest.exists()
    {
        sa_mod_manager_file_system::clear_read_only(&new_file.dest)
            .with_context(|| format!("make {} writable", new_file.dest.display()))?;
        // A scanner briefly holding the file refuses the delete; that clears.
        sa_mod_manager_file_system::remove_file_retrying(&new_file.dest)
            .with_context(|| format!("remove {}", new_file.dest.display()))?;
        log_debug!("removed: {}", new_file.dest.display());
        // Only for a journal from an earlier version, which cannot say which
        // directories it created; a current journal removes exactly those.
        if empty_parents.is_pruning()
        {
            remove_empty_parent_dirs(game_root, &new_file.dest)?;
        }
    }
    return Ok(());
}

fn remove_empty_parent_dirs(game_root: &Path, file: &Path) -> Result<(), AppError>
{
    let game_root = game_root
        .canonicalize()
        .with_context(|| format!("resolve game root {}", game_root.display()))?;
    let mut current = match file.parent() {
        Some(parent) => parent.to_path_buf(),
        None => return Ok(()),
    };
    // unbounded-loop: allow: parent cleanup stops at a missing directory, the game root, or an occupied parent
    loop
    {
        if !current.exists()
        {
            break;
        }
        let canonical = current
            .canonicalize()
            .with_context(|| format!("resolve {}", current.display()))?;
        if canonical == game_root || !canonical.starts_with(&game_root)
        {
            break;
        }
        if fs::read_dir(&current)
            .with_context(|| format!("read directory {}", current.display()))?
            .next()
            .is_none()
        {
            fs::remove_dir(&current)
                .with_context(|| format!("remove empty directory {}", current.display()))?;
            log_debug!("removed empty dir: {}", current.display());
        }
        else
        {
            break;
        }
        if !current.pop()
        {
            break;
        }
    }
    return Ok(());
}

/// Remove the directories the transaction created, deepest first, when they
/// are empty and inside the game root. A directory the game or the user put a
/// file into since is kept, and none that existed before the transaction is
/// ever touched. Files are already restored, so a directory that cannot be
/// removed is reported, not fatal.
fn remove_created_directories(game_root: &Path, directories: &[PathBuf])
{
    let Ok(canonical_root) = game_root.canonicalize() else {
        log_warn!("could not resolve game root {}; created directories kept", game_root.display());
        return;
    };
    for directory in directories.iter().rev()
    {
        let Ok(canonical) = directory.canonicalize() else {
            continue;
        };
        if canonical == canonical_root || !canonical.starts_with(&canonical_root)
        {
            log_warn!("not removing {}: outside the game root", directory.display());
            continue;
        }
        let empty = fs::read_dir(directory)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty
        {
            continue;
        }
        match fs::remove_dir(directory)
        {
            Ok(()) => log_debug!("removed created dir: {}", directory.display()),
            Err(err) => log_warn!("could not remove created dir {}: {err}", directory.display()),
        }
    }
}

/// `dest` as a changed destination when its bytes differ from the hash the
/// transaction recorded after writing it; `None` when they match, when no
/// hash was recorded, or when the file is gone.
fn changed_destination(dest: &Path, expected: Option<&str>) -> Result<Option<ChangedDestination>, AppError>
{
    let Some(expected) = expected else {
        return Ok(None);
    };
    if !dest.exists()
    {
        return Ok(None);
    }
    let actual = file_hash(dest)?;
    if actual == expected
    {
        return Ok(None);
    }
    return Ok(Some(ChangedDestination {
        dest: dest.to_path_buf(),
        expected: expected.to_string(),
        actual,
    }));
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    include!("../part_01_tests_01.rs");
}
