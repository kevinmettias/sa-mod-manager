//! Claiming the game folder for a permanent install, reporting a conflicting claim, and releasing it on success.

// check-test-coverage: allow-untested The tests in install_lock/tests.rs exercise these units and are named for the behavior they guarantee, not for each function they touch.
use super::{log_warn, Path, AppError, read_install_lock, install_lock_path, ensure_lock_parent, ErrorContext, fs, io, InstallLock, is_lock_owner_running, unknown_pid, write_lock_fields};

/// Claim the game folder for a permanent install.
///
/// Refuses if another install is already running (concurrency guard) or if a
/// previous install was interrupted and not yet recovered. The caller holds
/// the run lock, as every claimant does: that is what makes a record naming no
/// transaction safe to clear here.
pub(crate) fn acquire_install_lock(
    game_root: &Path,
    txid: &str,
    journal: &Path,
    _serialized: &super::super::run_lock::RunLock,
) -> Result<(), AppError>
{
    if let Some(existing) = read_install_lock(game_root)?
    {
        return Err(lock_conflict_error(&existing));
    }
    let path = install_lock_path(game_root);
    ensure_lock_parent(&path)?;
    // A record that names no transaction was left by a claimant that died, or
    // could not write, between creating the file and writing its fields: no
    // claimant writes one now, since each holds the run lock. Nothing changed
    // under it, so it is cleared rather than recovered; left in place, the
    // create below failed on it and refused every later install.
    if path.exists()
    {
        log_warn!("clearing an install lock record that names no transaction: {}", path.display());
        fs::remove_file(&path)
            .with_context(|| format!("clear unwritten install lock {}", path.display()))?;
    }
    // Create the marker atomically: `create_new` fails if the file already
    // exists, so a second install that raced past the check above cannot
    // silently overwrite our record (or we, theirs). The check above still runs
    // first only to produce a friendlier message in the common, uncontended case.
    return match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => finish_install_lock(file, &path, txid, journal),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            // Lost the race between the check and the create. Re-read to report
            // who won; fall back to a generic message if the winner already
            // released it (the lock file vanished between create and re-read).
            match read_install_lock(game_root)?
            {
                Some(existing) => Err(lock_conflict_error(&existing)),
                None => Err(AppError::Usage(
                    "another install claimed the game folder concurrently; try again".to_string(),
                )),
            }
        }
        Err(err) => {
            Err(AppError::from(err).context(format!("create install lock {}", path.display())))
        }
    };
}

pub(super) fn lock_conflict_error(existing: &InstallLock) -> AppError
{
    if is_lock_owner_running(existing)
    {
        return AppError::Usage(format!(
            "another install is already in progress (pid {}); wait for it to finish before installing again",
            unknown_pid(existing)
        ));
    }
    return AppError::Usage(format!(
        "a previous install (txid {}) was interrupted and left the game folder partially modified; run `recover` to roll it back before installing again",
        existing.txid
    ));
}

/// Write the record into the freshly created lock file; a failed write
/// leaves no half-written marker behind.
pub(super) fn finish_install_lock(
    mut file: fs::File,
    path: &Path,
    txid: &str,
    journal: &Path,
) -> Result<(), AppError>
{
    let written = write_lock_fields(&mut file, txid, journal, std::process::id());
    drop(file);
    if let Err(err) = written
    {
        // Nothing has been changed yet; a half-written record would only
        // stand in the way of the next install.
        if let Err(cleanup_err) = fs::remove_file(path)
        {
            log_warn!(
                "could not remove unwritten install lock {}: {cleanup_err}",
                path.display()
            );
        }
        return Err(err.context(format!("write install lock {}", path.display())));
    }
    return Ok(());
}

pub(crate) fn release_install_lock(game_root: &Path) -> Result<(), AppError>
{
    let path = install_lock_path(game_root);
    if path.exists()
    {
        fs::remove_file(&path)
            .with_context(|| format!("remove install lock {}", path.display()))?;
    }
    return Ok(());
}
