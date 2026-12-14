//! Checks every destination before anything is restored and settles those changed since the transaction wrote them.

use super::super::copy_journal::file_hash;
use super::{log_warn, Path, NewFileEntry, KeptDestinations, AppError, ensure_destination_allowed, BackupEntry, ensure_backup_allowed, destination_already_matches_backup, ensure_backup_hash_matches, PathBuf, ChangedFiles};

/// The trash kind of the files a run cleanup keeps.
pub(super) const CHANGED_FILES_TRASH_KIND: &str = "run-changes";

pub(super) fn preflight_new_files(
    game_root: &Path,
    new_files: &[NewFileEntry],
    skipped: &KeptDestinations,
    changed: &mut Vec<ChangedDestination>,
) -> Result<(), AppError>
{
    for new_file in new_files
    {
        if skipped.has_identity(&new_file.dest)
        {
            continue;
        }
        ensure_destination_allowed(game_root, &new_file.dest)?;
        let change = changed_destination(&new_file.dest, new_file.copied_hash.as_deref())?;
        changed.extend(change);
    }
    return Ok(());
}

pub(super) fn preflight_backups(
    game_root: &Path,
    backups: &[BackupEntry],
    skipped: &KeptDestinations,
    changed: &mut Vec<ChangedDestination>,
) -> Result<(), AppError>
{
    for backup in backups
    {
        if skipped.has_identity(&backup.dest)
        {
            continue;
        }
        ensure_destination_allowed(game_root, &backup.dest)?;
        ensure_backup_allowed(game_root, &backup.backup)?;
        if !backup.backup.exists()
        {
            return Err(AppError::Usage(format!(
                "missing backup for rollback: {}",
                backup.backup.display()
            )));
        }
        // The destination may already hold the original bytes even though the
        // run copied over them (or a later process restored them). In that case
        // the restore is a no-op, so the recorded post-copy hash must not abort
        // the rollback; check the original first, then the post-copy hash.
        if destination_already_matches_backup(&backup.dest, backup.backup_hash.as_deref())?
        {
            continue;
        }
        let change = changed_destination(&backup.dest, backup.copied_hash.as_deref())?;
        changed.extend(change);
        ensure_backup_hash_matches(&backup.backup, backup.backup_hash.as_deref())?;
    }
    return Ok(());
}

/// A destination whose bytes differ from the hash the transaction recorded
/// after writing it.
pub(super) struct ChangedDestination
{
    pub(super) dest: PathBuf,
    pub(super) expected: String,
    pub(super) actual: String,
}

/// Decide what becomes of the destinations that changed after the transaction
/// wrote them. Refusing names the first. Keeping copies their current bytes
/// into one trash batch before the rollback replaces or removes them, so
/// nothing the game or the player saved in them is lost.
pub(super) fn settle_changed_destinations(
    game_root: &Path,
    changed: &[ChangedDestination],
    policy: ChangedFiles,
) -> Result<(), AppError>
{
    let Some(first) = changed.first() else {
        return Ok(());
    };
    if policy == ChangedFiles::Refuse
    {
        return Err(AppError::Usage(format!(
            "rollback conflict: {} changed after this transaction (expected {}, found {})",
            first.dest.display(),
            first.expected,
            first.actual
        )));
    }
    let paths: Vec<PathBuf> = changed.iter().map(|change| change.dest.clone()).collect();
    let batch = crate::workspace::copy_paths_to_trash(game_root, CHANGED_FILES_TRASH_KIND, &paths)?;
    if let Some(batch) = batch
    {
        log_warn!(
            "kept {} file(s) changed since the run deployed them in the trash ({}); `trash restore` brings them back",
            paths.len(),
            batch.display()
        );
    }
    return Ok(());
}

/// `dest` as a changed destination when its bytes differ from the hash the
/// transaction recorded after writing it; `None` when they match, when no
/// hash was recorded, or when the file is gone.
pub(super) fn changed_destination(dest: &Path, expected: Option<&str>) -> Result<Option<ChangedDestination>, AppError>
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
