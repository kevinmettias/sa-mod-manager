//! Checks that a backup lies under the manager's backups and still holds the bytes it recorded.

use super::super::copy_journal::file_hash;
use super::{Path, AppError, state_directory, ErrorContext, PathBuf};

/// Whether `dest` already holds the bytes its first backup recorded. Used to
/// skip a restore that would write an intermediate backup over the original
/// (or fail on that intermediate's hash) when the final copy already restored
/// the base file.
pub(super) fn destination_already_matches_backup(dest: &Path, expected: Option<&str>) -> Result<bool, AppError>
{
    let Some(expected) = expected else {
        return Ok(false);
    };
    if !dest.exists()
    {
        return Ok(false);
    }
    return Ok(file_hash(dest)? == expected);
}

pub(super) fn ensure_backup_allowed(game_root: &Path, backup: &Path) -> Result<(), AppError>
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

pub(super) fn nearest_existing_parent(path: &Path) -> Result<PathBuf, AppError>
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

pub(super) fn ensure_backup_hash_matches(backup: &Path, expected: Option<&str>) -> Result<(), AppError>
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
