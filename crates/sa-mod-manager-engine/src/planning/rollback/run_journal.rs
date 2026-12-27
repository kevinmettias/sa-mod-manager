//! Recognizes a run's journal by the mode line in its header.

use super::{Path, fs};

/// Whether a journal records a run: its header says `mode=ephemeral-run`.
/// Only the header is read, since a run's journal can be large.
pub(crate) fn is_run_journal(path: &Path) -> bool
{
    use std::io::BufRead;
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    return std::io::BufReader::new(file)
        .lines()
        .take(JOURNAL_HEADER_LINES)
        .map_while(Result::ok)
        .any(|line| line.trim() == RUN_JOURNAL_MODE_LINE);
}

/// The header lines a journal writes before its first record.
pub(super) const JOURNAL_HEADER_LINES: usize = 16;

/// The header line that marks a run's journal.
pub(super) const RUN_JOURNAL_MODE_LINE: &str = "mode=ephemeral-run";
