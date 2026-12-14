//! The record a finished rollback appends to its journal, and the check for it.

use super::{Path, AppError, ErrorContext, fs, Write, unix_now};

/// The record a finished rollback appends to its journal. A journal rolls back
/// once: its records keep matching any later run that deploys the same files,
/// so rolling it back again would undo that run and put this run's older
/// originals over the current ones.
pub(super) const ROLLED_BACK_RECORD: &str = "rolled_back=";

/// Append the rolled-back record, synced. A torn final record is ended first
/// so the marker stands on its own line; rollback never parses the records of
/// a marked journal, so ending the torn line cannot make it act on it.
pub(super) fn mark_journal_rolled_back(journal_path: &Path, content: &str) -> Result<(), AppError>
{
    let mut journal = fs::OpenOptions::new()
        .append(true)
        .open(journal_path)
        .with_context(|| format!("open rollback journal {}", journal_path.display()))?;
    let separator = if content.is_empty() || content.ends_with('\n') { "" } else { "\n" };
    writeln!(journal, "{separator}{ROLLED_BACK_RECORD}{}", unix_now())
        .with_context(|| format!("write rollback journal {}", journal_path.display()))?;
    journal
        .sync_all()
        .with_context(|| format!("sync rollback journal {}", journal_path.display()))?;
    return Ok(());
}

/// Whether a journal carries the record a finished rollback appends to it.
pub(crate) fn is_journal_already_rolled_back(content: &str) -> bool
{
    return content.lines().any(|line| line.starts_with(ROLLED_BACK_RECORD));
}
