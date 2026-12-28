// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Serializes ephemeral `prepare-run`/`cleanup-run` actions in one game folder.
///
/// The guard holds an operating-system lock on `run.lock` for as long as it
/// lives. The OS releases it when the guard drops or the process dies, so
/// there is no stale lock to detect: no contender ever judges a record stale
/// and removes it, which raced (an owner between creating its lock and
/// writing its pid looked stale; two contenders clearing one crashed owner's
/// record could delete each other's live lock) and let a released guard
/// delete a lock it no longer owned. The file's pid record is informational.
pub struct RunLock
{
    file: fs::File,
}

impl Drop for RunLock
{
    fn drop(&mut self)
    {
        // Leave no owner record behind; closing the file releases the lock.
        if let Err(err) = self.file.set_len(0)
        {
            log_warn!("could not clear the run lock record: {err}");
        }
        let _ = self.file.unlock();
    }
}

/// Marks a record written under an OS lock. Such a record never blocks a
/// contender by itself: only the OS lock does.
const OS_LOCK_MARKER: &str = "lock=os";

pub fn acquire_run_lock(game_root: &Path) -> Result<RunLock, AppError>
{
    use std::io::{Read, Seek, SeekFrom};

    ensure_state(game_root)?;
    let path = run_lock_path(game_root);
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .with_context(|| format!("open run lock {}", path.display()))?;
    match file.try_lock()
    {
        Ok(()) => {}
        Err(fs::TryLockError::WouldBlock) => {
            return Err(AppError::Usage(RUN_IN_PROGRESS.to_string()));
        }
        Err(fs::TryLockError::Error(err)) => {
            return Err(AppError::from(err).context(format!("lock run lock {}", path.display())));
        }
    }
    // An earlier manager version held no OS lock: its record was the lock.
    // Honour one whose owner is still running; dropping `file` unlocks.
    let mut text = String::new();
    if let Err(err) = file.read_to_string(&mut text)
    {
        log_warn!("could not read run lock record {}: {err}", path.display());
    }
    let previous = parse_run_lock(&text);
    if !previous.os_locked && is_lock_owner_running(&previous)
    {
        return Err(AppError::Usage(format!(
            "another run is already in progress (pid {}); wait for it to finish or clean it up first",
            previous.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "unknown".to_string())
        )));
    }
    let mut record = format!("{OS_LOCK_MARKER}\npid={}\n", std::process::id());
    if let Some(ticks) = crate::game_launch::current_program_start_ticks()
    {
        record.push_str(&format!("start_ticks={ticks}\n"));
    }
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(record.as_bytes())?;
    file.sync_all()?;
    return Ok(RunLock { file });
}

/// Whether a run holds this game folder now: one that waits for its game to
/// close, or that is putting its files there. It only reads the record and
/// never tries the lock, which a run starting at that moment would find taken.
pub fn is_run_in_progress(game_root: &Path) -> bool
{
    return match fs::read_to_string(run_lock_path(game_root))
    {
        Ok(text) => is_lock_owner_running(&parse_run_lock(&text)),
        // Windows lets nobody read what another holds locked.
        Err(error) => error.raw_os_error() == Some(ERROR_LOCK_VIOLATION),
    };
}

/// What Windows answers to a read of a range another handle has locked.
const ERROR_LOCK_VIOLATION: i32 = 33;

struct RunLockFields
{
    pid: Option<u32>,
    start_ticks: Option<u64>,
    os_locked: bool,
}

const RUN_IN_PROGRESS: &str =
    "another run is already in progress; wait for it to finish or clean it up first";

fn run_lock_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("run.lock");
}

fn parse_run_lock(text: &str) -> RunLockFields
{
    let mut fields = RunLockFields {
        pid: None,
        start_ticks: None,
        os_locked: false,
    };
    for line in text.lines()
    {
        if line.trim() == OS_LOCK_MARKER
        {
            fields.os_locked = true;
        }
        else if let Some(value) = line.strip_prefix("pid=")
        {
            fields.pid = value.trim().parse().ok();
        }
        else if let Some(value) = line.strip_prefix("start_ticks=")
        {
            fields.start_ticks = value.trim().parse().ok();
        }
    }
    return fields;
}

fn is_lock_owner_running(fields: &RunLockFields) -> bool
{
    let Some(pid) = fields.pid else {
        return false;
    };
    // A reused PID is a different process: the creation fingerprint decides
    // when the record kept one.
    return crate::game_launch::is_program_running_as(pid, fields.start_ticks);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn lock_is_exclusive_and_released_on_drop()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-runlock-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        {
            let guard = acquire_run_lock(&root).fixture("first lock succeeds");
            let second = acquire_run_lock(&root);
            assert!(second.is_err(), "a live lock must refuse a second run");
            drop(guard);
        }
        let third = acquire_run_lock(&root).fixture("lock released on drop");
        drop(third);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_run_is_in_progress_for_as_long_as_its_lock_is_held()
    {
        let root = env::temp_dir().join(format!("sa-mod-manager-run-progress-{}-{}", std::process::id(), unix_now()));
        fs::create_dir_all(&root).fixture("create fixture");
        assert!(!is_run_in_progress(&root), "no run was ever made here");
        let guard = acquire_run_lock(&root).fixture("lock");
        assert!(is_run_in_progress(&root));
        drop(guard);
        assert!(!is_run_in_progress(&root), "the run is over");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_live_lock_is_never_taken_over_whatever_its_record_says()
    {
        // The owner's record can be momentarily empty (a new owner between
        // creating the lock and writing its pid) or name a dead process (a
        // contender that judged a crashed owner's record stale). Neither may
        // let a second owner in while the first is alive; the overwrites below
        // stand in for those windows and may themselves be refused.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-runlock-takeover-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        let path = run_lock_path(&root);
        let first = acquire_run_lock(&root).fixture("first owner");

        let _ = fs::write(&path, "");
        assert!(
            acquire_run_lock(&root).is_err(),
            "an unwritten record does not free a live lock"
        );
        let _ = fs::write(&path, "pid=4294967294\n");
        assert!(
            acquire_run_lock(&root).is_err(),
            "a record naming a dead process does not free a live lock"
        );

        drop(first);
        let next = acquire_run_lock(&root).fixture("the lock is free once its owner releases it");
        drop(next);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_lock_recorded_by_an_earlier_version_with_a_live_owner_is_honoured()
    {
        // Earlier versions held no OS lock; their record is the lock. A live
        // owner's record (this test process stands in for it) still refuses.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-runlock-legacy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(state_directory(&root)).fixture("create fixture");
        let mut record = format!("pid={}\n", std::process::id());
        if let Some(ticks) = crate::game_launch::current_program_start_ticks()
        {
            record.push_str(&format!("start_ticks={ticks}\n"));
        }
        fs::write(run_lock_path(&root), record).fixture("write legacy lock");
        assert!(acquire_run_lock(&root).is_err(), "a live legacy owner is honoured");

        fs::write(run_lock_path(&root), "pid=4294967294\n").fixture("write stale legacy lock");
        let guard = acquire_run_lock(&root).fixture("a dead legacy owner's lock is free");
        drop(guard);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
