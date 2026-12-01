use crate::prelude::*;

/// Serializes ephemeral `prepare-run`/`cleanup-run` actions in one game folder.
/// The guard removes the lock file on drop, so a normal error path releases it;
/// a crashed process leaves a stale lock that the next run clears.
pub(crate) struct RunLock
{
    path: PathBuf,
    armed: bool,
}

impl Drop for RunLock
{
    fn drop(&mut self)
    {
        if self.armed
        {
            if let Err(err) = fs::remove_file(&self.path)
                && err.kind() != io::ErrorKind::NotFound
            {
                log_warn!("could not release run lock {}: {err}", self.path.display());
            }
        }
    }
}

fn run_lock_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("run.lock");
}

struct RunLockFields
{
    pid: Option<u32>,
    start_ticks: Option<u64>,
}

pub(crate) fn acquire_run_lock(game_root: &Path) -> Result<RunLock, AppError>
{
    ensure_state(game_root)?;
    let path = run_lock_path(game_root);
    if let Some(existing) = read_run_lock(&path)?
    {
        if lock_owner_is_running(&existing)
        {
            return Err(AppError::Usage(format!(
                "another run is already in progress (pid {}); wait for it to finish or clean it up first",
                existing.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "unknown".to_string())
            )));
        }
        log_warn!("cleared stale run lock {}", path.display());
        fs::remove_file(&path)
            .with_context(|| format!("remove stale run lock {}", path.display()))?;
    }
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            writeln!(file, "pid={}", std::process::id())?;
            if let Some(ticks) = crate::game_launch::current_program_start_ticks()
            {
                writeln!(file, "start_ticks={ticks}")?;
            }
            file.sync_all()?;
            return Ok(RunLock { path, armed: true });
        }
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            // Lost the race against another process between the stale check and
            // create_new; treat it as a conflict rather than overwriting.
            return Err(AppError::Usage(
                "another run claimed the game folder concurrently; try again".to_string(),
            ));
        }
        Err(err) => {
            return Err(AppError::from(err).context(format!("create run lock {}", path.display())));
        }
    }
}

fn read_run_lock(path: &Path) -> Result<Option<RunLockFields>, AppError>
{
    let text = match fs::read_to_string(path)
    {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(AppError::from(err).context(format!("read run lock {}", path.display()))),
    };
    let mut fields = RunLockFields {
        pid: None,
        start_ticks: None,
    };
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("pid=")
        {
            fields.pid = value.trim().parse().ok();
        }
        else if let Some(value) = line.strip_prefix("start_ticks=")
        {
            fields.start_ticks = value.trim().parse().ok();
        }
    }
    return Ok(Some(fields));
}

fn lock_owner_is_running(fields: &RunLockFields) -> bool
{
    let Some(pid) = fields.pid else {
        return false;
    };
    if !crate::game_launch::is_child_program_running(pid)
    {
        return false;
    }
    // A reused PID is a different process; compare the creation fingerprint when
    // both sides recorded one.
    return match (fields.start_ticks, crate::game_launch::program_start_ticks(pid))
    {
        (Some(recorded), Some(current)) => recorded == current,
        _ => true,
    };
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
        fs::create_dir_all(&root).expect("create fixture");
        {
            let guard = acquire_run_lock(&root).expect("first lock succeeds");
            let second = acquire_run_lock(&root);
            assert!(second.is_err(), "a live lock must refuse a second run");
            drop(guard);
        }
        let third = acquire_run_lock(&root).expect("lock released on drop");
        drop(third);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
