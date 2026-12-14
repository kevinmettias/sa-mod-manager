//! Pending-run record files on disk: writing, reading, classifying, validating and forgetting them.

use super::super::super::san_andreas_mod_ui::{
    PendingRunRecord, PendingRunStatus,
};
use super::{Path, AppError, fs, unix_now, write_text_atomic, read_capped, rollback_journal_with_options, RollbackOptions, PathBuf, state_directory, OsStr, safe_name};

pub(in crate::ui::actions) const README_ACCEPT_MAX_BYTES: u64 = 64 * 1024;

pub(in crate::ui::actions) const RUN_OUTCOME_JOURNAL_MAX_BYTES: u64 = 64 * 1024 * 1024;

pub(in crate::ui::actions) fn remember_pending_run(
    game_root: &Path,
    journal: &Path,
    pid: Option<u32>,
) -> Result<(), AppError>
{
    let dir = pending_runs_directory(game_root);
    fs::create_dir_all(&dir)?;
    let path = pending_record_path(game_root, journal);
    let mut text = format!("journal={}\n", journal.display());
    if let Some(pid) = pid
    {
        text.push_str(&format!("pid={pid}\n"));
        // The id alone can later name another program; its creation
        // fingerprint tells the game apart from one given its id after it.
        if let Some(start) = crate::game_launch::program_start_ticks(pid)
        {
            text.push_str(&format!("pid_start={start}\n"));
        }
    }
    text.push_str(&format!("created_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

/// Mark a pending run whose launched process exited while the game may run on
/// in another process (a launcher, a Steam or Rockstar restart): the watcher
/// keeps it while the game runs, or for the grace period it needs to appear.
pub(in crate::ui::actions) fn mark_pending_run_handed_off(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    let mut text = read_capped(&path, README_ACCEPT_MAX_BYTES)?;
    if !text.ends_with('\n')
    {
        text.push('\n');
    }
    text.push_str(&format!("handed_off_unix={}\n", unix_now()));
    write_text_atomic(&path, &text)?;
    return Ok(());
}

pub(in crate::ui::actions) fn cleanup_journal_for_game_root(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    return validate_pending_journal(game_root, journal)
        .and_then(|_| rollback_journal_with_options(journal, game_root, RollbackOptions::after_play()))
        .and_then(|_| forget_pending_run(game_root, journal));
}

pub(in crate::ui::actions) fn load_pending_run_records(game_root: &Path) -> Result<Vec<PendingRunRecord>, AppError>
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

pub(in crate::ui::actions) fn read_pending_run_record(path: &Path) -> Result<Option<PendingRunRecord>, AppError>
{
    // A pending-run record is a handful of `key=value` lines; cap the read so a
    // corrupt/oversized file can't dictate our memory use.
    let text = read_capped(path, README_ACCEPT_MAX_BYTES)?;
    let mut journal = None;
    let mut handed_off_unix = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("journal=")
        {
            journal = Some(PathBuf::from(value));
        }
        else if let Some(value) = line.strip_prefix("handed_off_unix=")
        {
            handed_off_unix = value.parse::<u64>().ok();
        }
    }
    let Some(journal) = journal else {
        return Ok(None);
    };
    let mut record = classify_pending_run_record(path, journal, recorded_process(&text));
    if record.status == PendingRunStatus::Stale
    {
        handed_off_status(path, handed_off_unix, &mut record);
    }
    return Ok(Some(record));
}

pub(in crate::ui::actions) fn classify_pending_run_record(
    record_path: &Path,
    journal: PathBuf,
    process: RecordedProcess,
) -> PendingRunRecord
{
    let pid = process.pid;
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
                Some(pid) if process.is_running() => (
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

pub(in crate::ui::actions) fn validate_pending_journal(game_root: &Path, journal: &Path) -> Result<(), AppError>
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

/// A run whose launched process is gone is still in use while one of the
/// install's game programs runs (a launcher or a Steam or Rockstar restart
/// handed the game off), or, when its exit was marked as a handoff, for the
/// grace period the game needs to appear.
pub(in crate::ui::actions) fn handed_off_status(record_path: &Path, handed_off_unix: Option<u64>, record: &mut PendingRunRecord)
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

pub(in crate::ui::actions) fn is_pending_run_match_for_current_session(
    record: &PendingRunRecord,
    current_pid: Option<u32>,
) -> bool
{
    return current_pid.is_some() && record.status == PendingRunStatus::Running && record.pid == current_pid;
}

pub(in crate::ui::actions) fn forget_pending_run(game_root: &Path, journal: &Path) -> Result<(), AppError>
{
    let path = pending_record_path(game_root, journal);
    if path.exists()
    {
        fs::remove_file(path)?;
    }
    return Ok(());
}

/// Whether the program a pending run recorded still runs, judged with the
/// fingerprint its record file keeps beside the id.
pub(in crate::ui::actions) fn is_running_pending_run_process(game_root: &Path, record: &PendingRunRecord) -> bool
{
    let record_path = pending_record_path(game_root, &record.journal);
    let start_ticks = read_capped(&record_path, README_ACCEPT_MAX_BYTES)
        .ok()
        .and_then(|text| recorded_process(&text).start_ticks);
    return RecordedProcess {
        pid: record.pid,
        start_ticks,
    }
    .is_running();
}

pub(in crate::ui::actions) fn pending_record_path(game_root: &Path, journal: &Path) -> PathBuf
{
    let name = journal
        .file_stem()
        .and_then(OsStr::to_str)
        .map(safe_name)
        .unwrap_or_else(|| format!("pending-{}", unix_now()));
    return pending_runs_directory(game_root).join(format!("{name}.pending"));
}

/// The program a pending-run record names: its id and the creation
/// fingerprint taken with it (absent from records written before it was kept).
#[derive(Clone, Copy)]
pub(in crate::ui::actions) struct RecordedProcess
{
    pub(in crate::ui::actions) pid: Option<u32>,
    pub(in crate::ui::actions) start_ticks: Option<u64>,
}

impl RecordedProcess
{
    /// Judged as the install lock judges its owner, by one shared check: a
    /// live id whose fingerprint differs names a program started later.
    pub(in crate::ui::actions) fn is_running(self) -> bool
    {
        return self
            .pid
            .is_some_and(|pid| crate::game_launch::is_program_running_as(pid, self.start_ticks));
    }
}

pub(in crate::ui::actions) fn pending_runs_directory(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("pending-runs");
}

pub(in crate::ui::actions) fn recorded_process(text: &str) -> RecordedProcess
{
    let mut process = RecordedProcess {
        pid: None,
        start_ticks: None,
    };
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("pid=")
        {
            process.pid = value.parse::<u32>().ok();
        }
        else if let Some(value) = line.strip_prefix("pid_start=")
        {
            process.start_ticks = value.parse::<u64>().ok();
        }
    }
    return process;
}
