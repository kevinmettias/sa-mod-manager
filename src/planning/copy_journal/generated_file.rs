//! Journaled writes of manager-generated file contents such as modloader.ini and patched configs.

// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use super::{log_debug, log_warn, Path, CopyJournalContext, AppError, ErrorContext, fs, prepare_contained_parent, SharedJournal, journal_destination_state, sync_shared_journal, write_copy_line, temporary_sibling, Write, FNV_OFFSET, FNV_PRIME, replace_destination};

/// Write manager-generated `content` to `dest` as a fully journaled operation,
/// so an ephemeral run's rollback restores the prior file (or removes it when it
/// was new) exactly as it does for copied mod files. Used for `modloader.ini`
/// and patched configs, whose contents the manager synthesizes rather than
/// copies from a source tree. The bytes are written as given, so a file keeps
/// its own encoding (a UTF-16 config, a code-page `modloader.ini`).
///
/// The existing file is backed up (or recorded `new`) and the journal is fsynced
/// *before* the destructive write, matching [`apply_copy_file`]'s crash-safety.
pub(in crate::planning) fn apply_generated_bytes_with_journal(
    content: &[u8],
    dest: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    if crate::reporting::is_in_state_directory(dest, context.game_root)
    {
        return Err(AppError::Usage(format!(
            "refusing to write {}: it is in the manager's own state folder",
            dest.display()
        )));
    }
    // An unchanged generated file (the common case on a second prepare) needs no
    // backup, journal entry or write.
    if dest.exists()
    {
        let existing = fs::read(dest)
            .with_context(|| format!("read existing generated file {}", dest.display()))?;
        if existing == content
        {
            log_debug!("kept identical generated file: {}", dest.display());
            return Ok(());
        }
    }
    let canonical_game_root = context.game_root.canonicalize()?;
    prepare_contained_parent(dest, &canonical_game_root, &mut *context.journal)?;
    let game_root = context.game_root;
    let backup_root = context.backup_root;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    journal_destination_state(dest, game_root, backup_root, &journal, context.ledger)?;
    sync_shared_journal(&journal)?;
    let written_hash = write_and_hash(content, dest)?;
    // The synthetic "source" field is only journal metadata (rollback keys on the
    // destination); naming the dest keeps the line self-describing.
    write_copy_line(&journal, dest, dest, &written_hash)?;
    return Ok(());
}

/// Atomically write `content` to `dest` (temp + rename) and return its FNV hash,
/// mirroring [`copy_and_hash`] but for in-memory bytes rather than a source file.
pub(super) fn write_and_hash(content: &[u8], dest: &Path) -> Result<String, AppError>
{
    let temp = temporary_sibling(dest);
    let write_result = (|| -> Result<u64, AppError> {
        let mut output =
            fs::File::create(&temp).with_context(|| format!("create {}", temp.display()))?;
        output
            .write_all(content)
            .with_context(|| format!("write {}", temp.display()))?;
        output
            .sync_all()
            .with_context(|| format!("sync {}", temp.display()))?;
        let mut hash = FNV_OFFSET;
        for &byte in content
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        Ok(hash)
    })();
    let hash = match write_result {
        Ok(hash) => hash,
        Err(err) => {
            if let Err(cleanup_err) = fs::remove_file(&temp)
            {
                log_warn!("could not remove failed temp file {}: {cleanup_err}", temp.display());
            }
            return Err(err);
        }
    };
    if let Err(err) = replace_destination(&temp, dest)
    {
        if let Err(cleanup_err) = fs::remove_file(&temp)
        {
            log_warn!("could not remove unrenamed temp file {}: {cleanup_err}", temp.display());
        }
        return Err(
            AppError::from(err).context(format!("replace {} with generated file", dest.display()))
        );
    }
    return Ok(format!("fnv64:{hash:016x}"));
}
