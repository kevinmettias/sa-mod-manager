//! Replays a journal's actions newest first: restores each backup and removes each new file.

use super::super::copy_journal::file_hash;
use super::{log_debug, Path, RollbackJournal, KeptDestinations, AppError, RollbackAction, BackupEntry, ErrorContext, ensure_destination_allowed, ensure_backup_allowed, destination_already_matches_backup, fs, ensure_backup_hash_matches, copy_file_atomic, NewFileEntry};

pub(super) fn apply_rollback_actions(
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
                let entry = rollback.backups.get(*index).ok_or_else(missing_record_error)?;
                if skipped.has_identity(&entry.dest)
                {
                    continue;
                }
                restore_backup_file(game_root, entry)?
            }
            RollbackAction::NewFile(index) => {
                let entry = rollback.new_files.get(*index).ok_or_else(missing_record_error)?;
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

/// An action naming a record the parsed journal does not hold.
fn missing_record_error() -> AppError
{
    return AppError::Usage(
        "rollback journal is corrupt: an action names a record it does not hold; refusing to roll back a partially recorded transaction"
            .to_string(),
    );
}

pub(super) fn restore_backup_file(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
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

pub(super) fn restore_backup_bytes(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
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

/// Whether removing a file also prunes the directories left empty.
#[derive(Clone, Copy)]
pub(super) enum EmptyParents
{
    Prune,
    Keep,
}

impl EmptyParents
{
    pub(super) fn is_pruning(self) -> bool
    {
        return matches!(self, EmptyParents::Prune);
    }
}

pub(super) fn remove_new_file(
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

pub(super) fn remove_empty_parent_dirs(game_root: &Path, file: &Path) -> Result<(), AppError>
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
