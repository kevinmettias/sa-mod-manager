//! Undoing the files a failed install already changed.

use crate::prelude::PathBuf;
use crate::prelude::fs;

/// Undo in-process work after a failed file, returning how many actions could
/// not be completed. Zero means every touched destination is back to its
/// previous state, so the in-progress manifest can be discarded.
pub(super) fn undo_actions(undo: Vec<UndoAction>) -> usize
{
    let mut failures = 0usize;
    for action in undo.into_iter().rev()
    {
        match action
        {
            UndoAction::Remove(path) =>
            {
                if fs::remove_file(path).is_err()
                {
                    failures = failures.saturating_add(1);
                }
            }
            UndoAction::Restore { destination, backup, read_only } =>
            {
                let restored = fs::copy(&backup, &destination).is_ok()
                    && (!read_only || sa_mod_manager_file_system::mark_read_only(&destination).is_ok());
                if !restored
                {
                    failures = failures.saturating_add(1);
                }
            }
        }
    }
    return failures;
}

pub(super) enum UndoAction
{
    Remove(PathBuf),
    Restore
    {
        destination: PathBuf,
        backup: PathBuf,
        read_only: bool,
    },
}
