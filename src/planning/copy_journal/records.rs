//! The journal preamble, its backup, new and copy records, and durable journal flushes.

// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use super::{fs, Path, AppError, Write, escape_value, ErrorContext};

/// A journal file shared across copy workers. Line writes and durability syncs
/// are serialized under the lock; the heavy byte-copying runs outside it.
pub(super) type SharedJournal<'journal_file> = Mutex<&'journal_file mut fs::File>;

/// Header line declaring that the journal records every directory the copy
/// engine creates (`mkdir=`), so rollback removes exactly those and no other.
pub(crate) const DIRECTORIES_JOURNALED: &str = "dirs=journaled";

/// Header record naming the game folder a journal's records were written in.
/// Every record names its file by absolute path; once the folder has moved or
/// been copied, rollback finds the same files in the folder as it is now.
pub(crate) const GAME_ROOT_RECORD: &str = "game_root=";

/// The records every transaction journal opens with.
pub(crate) fn write_journal_preamble(journal: &mut fs::File, game_root: &Path) -> Result<(), AppError>
{
    writeln!(journal, "version=1")?;
    writeln!(journal, "{DIRECTORIES_JOURNALED}")?;
    writeln!(journal, "{GAME_ROOT_RECORD}{}", escape_value(&game_root.display().to_string()))?;
    return Ok(());
}

/// The fourth `backup=` field when the original file was read-only.
pub(crate) const BACKUP_READ_ONLY_MARKER: &str = "ro";

pub(super) fn write_backup_line(
    journal: &SharedJournal,
    dest: &Path,
    backup: &Path,
    backup_hash: &str,
) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // The original's read-only attribute (a config kept from being rewritten)
    // is cleared to replace it; the record keeps it so rollback restores it.
    let read_only = fs::metadata(dest).is_ok_and(|metadata| metadata.permissions().readonly());
    let read_only_field = if read_only { format!("|{BACKUP_READ_ONLY_MARKER}") } else { String::new() };
    // One write per record: a killed process can leave a record absent, never
    // cut in half (rollback ignores an unterminated final line).
    let record = format!(
        "backup={}|{}|{}{read_only_field}\n",
        escape_value(&dest.display().to_string()),
        escape_value(&backup.display().to_string()),
        backup_hash
    );
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write backup journal entry for {}", dest.display()))?;
    return Ok(());
}

pub(super) fn write_new_line(journal: &SharedJournal, dest: &Path) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let record = format!("new={}\n", escape_value(&dest.display().to_string()));
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write new-file journal entry for {}", dest.display()))?;
    return Ok(());
}

pub(super) fn write_copy_line(
    journal: &SharedJournal,
    file: &Path,
    dest: &Path,
    copied_hash: &str,
) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let record = format!(
        "copy={}|{}|{}\n",
        escape_value(&file.display().to_string()),
        escape_value(&dest.display().to_string()),
        copied_hash
    );
    guard
        .write_all(record.as_bytes())
        .with_context(|| format!("write copy journal entry for {}", dest.display()))?;
    return Ok(());
}

/// Durably flush the shared journal (under its lock).
pub(super) fn sync_shared_journal(journal: &SharedJournal) -> Result<(), AppError>
{
    let mut guard = journal
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.flush().with_context(|| "flush journal")?;
    guard.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}

/// Flush the journal file's buffered contents through to durable storage.
///
/// On Windows this maps to `FlushFileBuffers`; the journal is opened for
/// writing so the call is permitted.
pub(in crate::planning) fn sync_journal(journal: &mut fs::File) -> Result<(), AppError>
{
    journal.flush().with_context(|| "flush journal")?;
    journal.sync_all().with_context(|| "sync journal to disk")?;
    return Ok(());
}
