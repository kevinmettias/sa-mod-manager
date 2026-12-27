//! Putting mod files into the game's archives as journaled changes.

// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use super::{AppError, CopyJournalContext, SharedJournal, file_hash, fs, journal_destination_state, log_warn, prepare_contained_parent, replace_destination, sync_shared_journal, temporary_sibling, write_copy_line};
use super::ledger::ArchiveEdits;
use crate::prelude::*;
use crate::workspace::ArchiveEdit;

/// Marks where a transaction's archive edits begin: what follows belongs to no
/// one mod.
pub(crate) const ARCHIVE_EDITS_RECORD: &str = "archive_edits=";
/// One mod file that became an archive entry.
pub(crate) const ARCHIVE_ENTRY_RECORD: &str = "archive_entry=";

/// Make every archive edit the transaction owes. It comes after the last step
/// that can bring an archive or change a file that goes into one.
pub(in crate::planning) fn apply_owed_archive_edits(context: &mut CopyJournalContext) -> Result<(), AppError>
{
    let owed = context.ledger.take_owed();
    let archives = owed.by_archive();
    if archives.is_empty()
    {
        return Ok(());
    }
    writeln!(context.journal, "{ARCHIVE_EDITS_RECORD}{}", archives.len())?;
    for archive in &archives
    {
        apply_archive_edits(archive, context)?;
    }
    return Ok(());
}

/// Back the archive up through the journal, write the edited archive beside it,
/// and swap it in. Rollback restores it as it does any overwritten game file.
///
/// The edited archive's hash is recorded before the swap: recorded after it, a
/// killed transaction would leave bytes its journal calls someone else's
/// change. Rollback accepts every hash the transaction recorded for a file, so
/// it works on both sides of the swap.
fn apply_archive_edits(wanted: &ArchiveEdits, context: &mut CopyJournalContext) -> Result<(), AppError>
{
    let archive = context.game_root.join(&wanted.archive);
    if !archive.is_file()
    {
        let first = wanted.edits.first().map(|owed| return owed.edit.payload.display().to_string());
        return Err(AppError::Usage(format!(
            "{} cannot go into {}: the game folder has no such archive",
            first.unwrap_or_default(),
            wanted.archive.display()
        )));
    }
    for owed in &wanted.edits
    {
        writeln!(
            context.journal,
            "{ARCHIVE_ENTRY_RECORD}{}|{}|{}|{}",
            escape_value(&owed.mod_id),
            escape_value(&archive.display().to_string()),
            escape_value(&owed.edit.entry),
            escape_value(&owed.edit.payload.display().to_string())
        )?;
    }
    let canonical_game_root = context.game_root.canonicalize()?;
    prepare_contained_parent(&archive, &canonical_game_root, &mut *context.journal)?;
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    journal_destination_state(&archive, context.game_root, context.backup_root, &journal, context.ledger)?;
    sync_shared_journal(&journal)?;
    let staged = temporary_sibling(&archive);
    if staged.exists()
    {
        fs::remove_file(&staged)
            .with_context(|| format!("remove stale staged file {}", staged.display()))?;
    }
    let edits: Vec<ArchiveEdit<'_>> = wanted
        .edits
        .iter()
        .map(|owed| return ArchiveEdit { entry: &owed.edit.entry, payload: &owed.edit.payload })
        .collect();
    crate::workspace::write_edited_archive(context.deployment.game_plugins(), &archive, &edits, &staged)?;
    let hash = file_hash(&staged)?;
    // As for a generated file, the source field names the destination.
    write_copy_line(&journal, &archive, &archive, &hash)?;
    sync_shared_journal(&journal)?;
    if let Err(err) = replace_destination(&staged, &archive)
    {
        if let Err(cleanup) = fs::remove_file(&staged)
        {
            log_warn!("could not remove unrenamed archive {}: {cleanup}", staged.display());
        }
        return Err(AppError::from(err)
            .context(format!("replace {} with its edited copy", archive.display())));
    }
    return Ok(());
}
