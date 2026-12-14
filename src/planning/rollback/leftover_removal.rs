//! Removes the staged copies and the created directories a transaction left in the game folder.

use super::super::copy_journal::temporary_sibling;
use super::{log_warn, log_debug, RollbackJournal, fs, Path, PathBuf};

/// Remove the staged copies (`<dest>.sa-tmp`) a transaction killed mid-copy
/// left beside its destinations: a partial file in the game folder nothing
/// else ever removes. Every destination is journaled before its copy starts,
/// so the journal names each place one can be.
pub(super) fn remove_staged_copies(rollback: &RollbackJournal)
{
    let destinations = rollback
        .backups
        .iter()
        .map(|backup| &backup.dest)
        .chain(rollback.new_files.iter().map(|new_file| &new_file.dest));
    for dest in destinations
    {
        let staged = temporary_sibling(dest);
        if staged.is_file()
            && let Err(err) = fs::remove_file(&staged)
        {
            log_warn!("could not remove the staged copy {}: {err}", staged.display());
        }
    }
}

/// Remove the directories the transaction created, deepest first, when they
/// are empty and inside the game root. A directory the game or the user put a
/// file into since is kept, and none that existed before the transaction is
/// ever touched. Files are already restored, so a directory that cannot be
/// removed is reported, not fatal.
pub(super) fn remove_created_directories(game_root: &Path, directories: &[PathBuf])
{
    let Ok(canonical_root) = game_root.canonicalize() else {
        log_warn!("could not resolve game root {}; created directories kept", game_root.display());
        return;
    };
    for directory in directories.iter().rev()
    {
        let Ok(canonical) = directory.canonicalize() else {
            continue;
        };
        if canonical == canonical_root || !canonical.starts_with(&canonical_root)
        {
            log_warn!("not removing {}: outside the game root", directory.display());
            continue;
        }
        let empty = fs::read_dir(directory)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty
        {
            continue;
        }
        match fs::remove_dir(directory)
        {
            Ok(()) => log_debug!("removed created dir: {}", directory.display()),
            Err(err) => log_warn!("could not remove created dir {}: {err}", directory.display()),
        }
    }
}
