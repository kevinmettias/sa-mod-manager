//! Recording a destination's prior state: a deduplicated backup of its original, or a record that it is new.

use super::{DeploymentLedger, Path, SharedJournal, AppError, backup_relative_for_destination, ErrorContext, fs, write_backup_line, write_new_line, file_hashes, state_directory, copy_file_atomic};

pub(super) fn journal_destination_state(
    dest: &Path,
    game_root: &Path,
    backup_root: &Path,
    journal: &SharedJournal,
    ledger: &DeploymentLedger,
) -> Result<(), AppError>
{
    if dest.exists()
    {
        // This transaction created the file and rollback deletes it: there is
        // no original to keep, and an archive a mod brought can be large.
        if ledger.has_created(dest, game_root)
        {
            return Ok(());
        }
        let relative_backup = backup_relative_for_destination(game_root, dest)?;
        let backup = backup_root.join(relative_backup);
        // A destination can be written more than once in one transaction (two
        // install roots targeting the same file, or a settings preset layered
        // over a default). The first backup is the true original; never
        // overwrite it with an intermediate state, or rollback restores the
        // wrong bytes and its hash check fails.
        if backup.exists()
        {
            return Ok(());
        }
        if let Some(parent) = backup.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create backup directory {}", parent.display()))?;
        }
        // Back up the original through a content-addressed store: identical
        // originals are hardlinked instead of copied, so repeated runs over the
        // same large data files do not multiply backup space.
        let backup_hash = backup_original(dest, &backup, game_root)?;
        write_backup_line(journal, dest, &backup, &backup_hash)?;
    }
    else
    {
        write_new_line(journal, dest)?;
        ledger.note_created(dest, game_root);
    }
    return Ok(());
}

/// Back up `dest` to `backup`, deduplicating identical originals through a
/// content-addressed store. The returned hash is the FNV hash recorded in the
/// journal.
pub(super) fn backup_original(dest: &Path, backup: &Path, game_root: &Path) -> Result<String, AppError>
{
    let (fnv_hash, sha256) = file_hashes(dest)?;
    let store = crate::workspace::ContentStore::with_hex_names(
        state_directory(game_root).join("backup-store"),
    );
    // `ensure` copies atomically and verifies the stored bytes against the
    // hash, so a store entry can never be a partial or wrong-content backup.
    let object = store.ensure(dest, &sha256)?;
    match fs::hard_link(&object, backup)
    {
        Ok(()) => {}
        Err(_) => {
            // Hardlinks can fail across volumes or on an unsupported filesystem;
            // fall back to a real copy so rollback still has its backup.
            copy_file_atomic(&object, backup)?;
        }
    }
    return Ok(fnv_hash);
}
