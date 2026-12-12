
fn load_pending_run_records(game_root: &Path) -> Result<Vec<PendingRunRecord>, AppError>
{
    let dir = pending_runs_directory(game_root);
    let mut records = Vec::new();
    if !dir.exists()
    {
        return Ok(records);
    }
    for entry in fs::read_dir(dir)?
    {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        if let Some(record) = read_pending_run_record(&path)?
        {
            records.push(record);
        }
    }
    records.sort_by(|left, right| left.journal.cmp(&right.journal));
    return Ok(records);
}

fn read_pending_run_record(path: &Path) -> Result<Option<PendingRunRecord>, AppError>
{
    // A pending-run record is a handful of `key=value` lines; cap the read so a
    // corrupt/oversized file can't dictate our memory use.
    let text = read_capped(path, README_ACCEPT_MAX_BYTES)?;
    let mut journal = None;
    let mut pid = None;
    let mut handed_off_unix = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("journal=")
        {
            journal = Some(PathBuf::from(value));
        }
        else if let Some(value) = line.strip_prefix("pid=")
        {
            pid = value.parse::<u32>().ok();
        }
        else if let Some(value) = line.strip_prefix("handed_off_unix=")
        {
            handed_off_unix = value.parse::<u64>().ok();
        }
    }
    let Some(journal) = journal else {
        return Ok(None);
    };
    let mut record = classify_pending_run_record(path, journal, pid);
    if record.status == PendingRunStatus::Stale
    {
        handed_off_status(path, handed_off_unix, &mut record);
    }
    return Ok(Some(record));
}

fn classify_pending_run_record(
    record_path: &Path,
    journal: PathBuf,
    pid: Option<u32>,
) -> PendingRunRecord
{
    let game_root = record_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
    return match validate_pending_journal(&game_root, &journal)
    {
        Ok(()) => {
            let (status, detail) = match pid {
                Some(pid) if is_child_program_running(pid) => (
                    PendingRunStatus::Running,
                    format!("process {pid} is still running"),
                ),
                Some(pid) => (
                    PendingRunStatus::Stale,
                    format!("process {pid} is not running"),
                ),
                None => (
                    PendingRunStatus::Unknown,
                    "no process id was recorded".to_string(),
                ),
            };
            PendingRunRecord {
                journal,
                pid,
                status,
                detail,
            }
        }
        Err(err) => PendingRunRecord {
            journal,
            pid,
            status: PendingRunStatus::Invalid,
            detail: err.to_string(),
        },
    };
}

/// A run whose launched process is gone is still in use while one of the
/// install's game programs runs (a launcher or a Steam or Rockstar restart
/// handed the game off), or, when its exit was marked as a handoff, for the
/// grace period the game needs to appear.
fn handed_off_status(record_path: &Path, handed_off_unix: Option<u64>, record: &mut PendingRunRecord)
{
    let game_root = record_path
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::settings::default_game_root);
    let running = crate::game_launch::running_install_programs(&game_root);
    if !running.is_empty()
    {
        record.status = PendingRunStatus::Running;
        record.detail = format!(
            "the game runs on in process {}",
            running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
        );
        return;
    }
    let grace = crate::game_launch::handoff_grace().as_secs();
    if handed_off_unix.is_some_and(|marked| unix_now().saturating_sub(marked) < grace)
    {
        record.status = PendingRunStatus::Running;
        record.detail = "waiting for the game the launcher handed off to".to_string();
    }
}

fn validate_pending_journal(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let journals_root = state_directory(game_root).join("journals");
    let root = journals_root.canonicalize()?;
    let journal_path = journal.canonicalize()?;
    if !journal_path.starts_with(&root)
    {
        return Err(AppError::Usage(format!(
            "pending journal must be under manager journals: {}",
            journals_root.display()
        )));
    }
    let content = read_capped(journal, RUN_OUTCOME_JOURNAL_MAX_BYTES)?;
    if !content.lines().any(|line| line == "mode=ephemeral-run")
    {
        return Err(AppError::Usage(format!(
            "pending journal is not an ephemeral run journal: {}",
            journal.display()
        )));
    }
    // A header-only journal is a legitimate no-op run: every file already
    // matched its source. Cleanup has nothing to restore, which is not an error.
    return Ok(());
}

fn is_pending_run_match_for_current_session(
    record: &PendingRunRecord,
    current_pid: Option<u32>,
) -> bool
{
    return current_pid.is_some() && record.status == PendingRunStatus::Running && record.pid == current_pid;
}

fn forget_pending_run(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    if path.exists()
    {
        fs::remove_file(path)?;
    }
    return Ok(());
}

fn pending_record_path(game_root: &Path, journal: &Path) -> PathBuf
{
    let name = journal
        .file_stem()
        .and_then(OsStr::to_str)
        .map(safe_name)
        .unwrap_or_else(|| format!("pending-{}", unix_now()));
    return pending_runs_directory(game_root).join(format!("{name}.pending"));
}

fn pending_runs_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("pending-runs");
}

fn is_child_program_running(pid: u32) -> bool
{
    // Single source of truth: the same OpenProcess-based liveness check the
    // install lock uses, rather than a second copy that could drift from it.
    return crate::game_launch::is_child_program_running(pid);
}
