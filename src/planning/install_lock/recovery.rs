//! Detecting an install that was interrupted mid-transaction and rolling it back.

// check-test-coverage: allow-untested The tests in install_lock/tests.rs exercise these units and are named for the behavior they guarantee, not for each function they touch.
use super::{Path, InstallLock, AppError, read_install_lock, is_lock_owner_running, unknown_pid, release_install_lock};

/// Report an interrupted install (lock present, owning process gone), if any.
pub(crate) fn interrupted_install(game_root: &Path) -> Result<Option<InstallLock>, AppError>
{
    return match read_install_lock(game_root)? {
        Some(lock) if !is_lock_owner_running(&lock) => Ok(Some(lock)),
        _ => Ok(None),
    };
}

/// Roll back an interrupted install and clear its lock.
///
/// Returns the recovered transaction id, or `None` when there is nothing to
/// recover. Refuses while the owning install is still running.
pub(crate) fn recover_interrupted_install(game_root: &Path) -> Result<Option<String>, AppError>
{
pub(crate)     use super::super::rollback::rollback_journal;
    let Some(lock) = read_install_lock(game_root)? else {
        return Ok(None);
    };
    if is_lock_owner_running(&lock)
    {
        return Err(AppError::Usage(format!(
            "an install is currently in progress (pid {}); cannot recover while it is running",
            unknown_pid(&lock)
        )));
    }
    // The rollback below changes the game folder, which every other command
    // that does so serializes through the run lock.
    let _run_lock = super::super::run_lock::acquire_run_lock(game_root)?;
    if lock.journal.exists()
    {
        rollback_journal(&lock.journal, game_root)?;
    }
    release_install_lock(game_root)?;
    return Ok(Some(lock.txid));
}
