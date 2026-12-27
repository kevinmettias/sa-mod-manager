//! The pending-run watcher: polling the game process, recording its exit and cleaning up finished or stale runs.

use super::super::super::window::{
    ConfirmAction, PendingConfirm, PendingRunRecord, PendingRunStatus, ManagerWindow,
};
use super::{log_warn, pending_record_path, load_pending_run_records, Instant, ExitStatus, Duration, unix_now, mark_pending_run_handed_off, RUN_RESULT_SUCCESS, RUN_RESULT_GAME_ERROR, RunOutcome, MILLISECONDS_PER_SECOND, write_run_outcome, state_directory, is_running_pending_run_process, is_pending_run_match_for_current_session, Path, AppError, acquire_run_lock, cleanup_journal_for_game_root, fs};

impl ManagerWindow
{
    pub(crate) fn cleanup_pending_run(&mut self)
    {
        let Some(record) = self.selected_pending_run() else {
            self.status = "no cleanup record selected".to_string();
            return;
        };
        if self.is_pending_run_running(&record)
        {
            self.status = "game is still running; cleanup is blocked".to_string();
            return;
        }
        let journal = record.journal.clone();
        let cleanup_result = self.cleanup_journal(&journal);
        self.set_action_result(
            "cleaned temporary files",
            cleanup_result.map(|_| "cleaned temporary files".to_string()),
        );
        if !pending_record_path(&self.game_root(), &journal).exists()
        {
            self.pending_journal = None;
        }
        self.refresh_pending_runs();
    }
}

impl ManagerWindow
{
    pub(crate) fn cleanup_pending_run_record(&mut self, record: PendingRunRecord)
    {
        if self.is_pending_run_running(&record)
        {
            self.status = "game is still running; cleanup is blocked".to_string();
            return;
        }
        let journal = record.journal.clone();
        let cleanup_result = self.cleanup_journal(&journal);
        self.set_action_result(
            "cleaned temporary files",
            cleanup_result.map(|_| "cleaned temporary files".to_string()),
        );
        if self
            .pending_journal
            .as_ref()
            .map(|pending| pending == &journal)
            .unwrap_or(false)
        {
            self.pending_journal = None;
        }
        self.refresh_pending_runs();
    }
}

impl ManagerWindow
{
    pub(crate) fn cleanup_stale_pending_runs(&mut self)
    {
        let stale_runs = self.stale_runs_newest_first();
        if stale_runs.is_empty()
        {
            self.status = "no finished runs need cleanup".to_string();
            return;
        }

        let mut cleaned: usize = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            // Through the run lock, as the automatic cleanup does: a run another
            // process is preparing must not be rolled back under it.
            let result = self.cleanup_journal(&record.journal);
            match result
            {
                Ok(()) => cleaned = cleaned.saturating_add(1),
                Err(err) => {
                    first_error = Some(err);
                    break;
                }
            }
        }
        self.refresh_pending_runs();
        self.status = match first_error {
            Some(err) => format!("cleaned {cleaned} finished runs; then failed: {err}"),
            None => format!("cleaned {cleaned} finished runs"),
        };
    }
}

impl ManagerWindow
{
    pub(crate) fn refresh_pending_runs(&mut self)
    {
        self.pending_runs = load_pending_run_records(&self.game_root()).unwrap_or_default();
        if self.pending_journal.is_none()
        {
            self.pending_journal = self
                .pending_runs
                .first()
                .map(|record| record.journal.clone());
        }
        if !self.pending_runs.is_empty() && !self.recovery_focus_applied
        {
            self.tab = crate::state::UiTab::Run;
            self.recovery_focus_applied = true;
        }
    }

    pub(crate) fn tick_pending_run_watcher(&mut self)
    {
        self.poll_game_child();
        if self.last_pending_watch.elapsed() < crate::settings::pending_run_watch_interval()
        {
            return;
        }
        self.last_pending_watch = Instant::now();
        self.cleanup_finished_pending_runs();
    }

    pub(crate) fn poll_game_child(&mut self)
    {
        let Some(child) = &mut self.game_child else {
            return;
        };
        match child.try_wait()
        {
            Ok(Some(status)) => self.handle_game_exit(status),
            Ok(None) => {}
            Err(err) => {
                self.game_child = None;
                self.active_run = None;
                self.status = format!("could not check game process: {err}");
            }
        }
    }
    pub(in crate::actions) fn handle_game_exit(&mut self, status: ExitStatus)
    {
        let journal = self.pending_journal.to_owned();
        self.game_child = None;
        // The process the launch started is not always the game: a launcher,
        // or a game Steam or the Rockstar launcher restarts, hands it to
        // another process and exits. Such a run stays (and keeps its lock)
        // until the pending-run watcher sees the game closed.
        let launched_for = self.active_run.as_ref().map_or(Duration::ZERO, |active| {
            Duration::from_secs(unix_now().saturating_sub(active.started_unix))
        });
        let game_root = self.game_root();
        // A crash is not a hand-off: the run is cleaned up at once.
        let handed_off = !crate::game_launch::is_crash_exit(status)
            && (crate::game_launch::is_ended_quickly(launched_for)
                || !crate::game_launch::running_install_programs(&game_root).is_empty());
        if handed_off
            && let Some(journal) = &journal
            && mark_pending_run_handed_off(&game_root, journal).is_ok()
        {
            self.record_run_exit_outcome(status);
            self.refresh_pending_runs();
            self.status = "the launched process exited; cleaning up once the game it started has closed".to_string();
            return;
        }
        self.record_run_exit_outcome(status);
        // A crash or hang: say so, where it crashed and where the report is,
        // and name an injector that ran in it.
        let failure = (!status.success()).then(|| {
            let note = self
                .active_run
                .as_ref()
                .and_then(|active| crate::workspace::special_k_session_note(&game_root, active.started_unix));
            let crash = self.active_run.as_ref().and_then(|active| {
                crate::game_launch::report_crash_since(&game_root, &game_root, &active.profile, active.started_unix)
            });
            let mut failure = match crash
            {
                Some(crash) => format!("; {}; crash report: {}", crash.headline, crash.report.display()),
                None => format!("; the game exited with {status}"),
            };
            if let Some(note) = note
            {
                failure.push_str(&format!("; {note}"));
            }
            return failure;
        });
        if let Some(journal) = journal
        {
            match self.cleanup_journal(&journal)
            {
                Ok(()) =>
                {
                    self.record_cleanup_after_exit();
                    if let Some(failure) = failure
                    {
                        self.status.push_str(&failure);
                    }
                }
                Err(err) => {
                    self.refresh_pending_runs();
                    self.status = format!("game exited; automatic cleanup failed: {err}");
                }
            }
        }
        else
        {
            self.cleanup_finished_pending_runs();
        }
    }
    /// Persist the full outcome (result, exit code, duration, launch args) of the
    /// run this session launched, once its game process has exited. Only possible
    /// while we still hold the `ActiveRun` context; a no-op otherwise.
    pub(in crate::actions) fn record_run_exit_outcome(&mut self, status: ExitStatus)
    {
        let Some(active) = self.active_run.as_ref() else {
            return;
        };
        let finished_unix = unix_now();
        let (result, exit_code) = if status.success() {
            (RUN_RESULT_SUCCESS, status.code())
        } else {
            (RUN_RESULT_GAME_ERROR, status.code())
        };
        let outcome = RunOutcome {
            version: 1,
            txid: active.txid.clone(),
            profile: active.profile.clone(),
            result: result.to_string(),
            exit_code,
            duration_ms: Some(
                finished_unix
                    .saturating_sub(active.started_unix)
                    .saturating_mul(MILLISECONDS_PER_SECOND),
            ),
            launch_args: active.launch_args.clone(),
            started_unix: active.started_unix,
            finished_unix,
        };
        if let Err(err) = write_run_outcome(&state_directory(&self.game_root()), &outcome)
        {
            log_warn!("could not record run outcome: {err}");
        }
    }

    pub(in crate::actions) fn selected_pending_run(&self) -> Option<PendingRunRecord>
    {
        if let Some(journal) = &self.pending_journal
        {
            if let Some(record) = self
                .pending_runs
                .iter()
                .find(|record| &record.journal == journal)
            {
                return Some(record.clone());
            }
            return Some(PendingRunRecord {
                journal: journal.clone(),
                pid: None,
                status: PendingRunStatus::Unknown,
                detail: "selected cleanup record is not tracked".to_string(),
            });
        }
        return self.pending_runs.first().cloned();
    }

    pub(in crate::actions) fn is_pending_run_running(&mut self, record: &PendingRunRecord) -> bool
    {
        self.poll_game_child();
        if self.game_child.is_some()
        {
            return true;
        }
        return record.status == PendingRunStatus::Running
            || is_running_pending_run_process(&self.game_root(), record);
    }

    pub(in crate::actions) fn has_unsafe_pending_runs_for_launch(&self) -> bool
    {
        return self.pending_runs
            .iter()
            .any(|record| !self.is_pending_run_current_session_running(record));
    }

    pub(in crate::actions) fn is_pending_run_current_session_running(&self, record: &PendingRunRecord) -> bool
    {
        return is_pending_run_match_for_current_session(
            record,
            self.game_child.as_ref().map(|child| child.id()),
        );
    }

    pub(crate) fn pending_cleanup_summary(&self) -> Option<String>
    {
        if self.pending_runs.is_empty()
        {
            return None;
        }
        let stale = self.count_pending_status(PendingRunStatus::Stale);
        let running = self.count_pending_status(PendingRunStatus::Running);
        let unknown = self.count_pending_status(PendingRunStatus::Unknown);
        let invalid = self.count_pending_status(PendingRunStatus::Invalid);
        return Some(format!(
            "{} temporary runs need cleanup: {stale} finished, {running} running, {unknown} unknown, {invalid} invalid",
            self.pending_runs.len()
        ));
    }

    pub(in crate::actions) fn count_pending_status(&self, status: PendingRunStatus) -> usize
    {
        return self.pending_runs
            .iter()
            .filter(|record| record.status == status)
            .count();
    }

        /// Every UI cleanup goes through here (game exit, the watcher, Clean). If
    /// this session launched a run it already holds the run lock; otherwise the
    /// lock is taken, so a cleanup never rolls back under another process's run.
    /// Cleaning the session's own run ends it and releases its lock, whichever
    /// path finally succeeded.
    pub(in crate::actions) fn cleanup_journal(&mut self, journal: &Path) -> Result<(), AppError>
    {
        let game_root = self.game_root();
        let _run_lock = if self.active_run.is_some() {
            None
        } else {
            Some(acquire_run_lock(&game_root)?)
        };
        cleanup_journal_for_game_root(&game_root, journal)?;
        let own_run = self.pending_journal.as_deref() == Some(journal)
            || self
                .active_run
                .as_ref()
                .is_some_and(|active| active.journal == journal);
        if own_run
        {
            self.pending_journal = None;
            self.active_run = None;
        }
        return Ok(());
    }

    /// Finished runs in the order a cleanup must undo them: the newest first.
    /// A run stacked on another can replace the earlier one's files, and the
    /// earlier one's rollback refuses a file changed after it, so undoing them
    /// oldest first (journal-name order) stopped at the first and left the
    /// game folder modded on every pass. Journals are created when their run
    /// starts, so their creation time orders them.
    pub(in crate::actions) fn stale_runs_newest_first(&mut self) -> Vec<PendingRunRecord>
    {
        self.refresh_pending_runs();
        let mut stale_runs = self
            .pending_runs
            .iter()
            .filter(|record| record.status == PendingRunStatus::Stale)
            .cloned()
            .collect::<Vec<_>>();
        let started = |journal: &Path| {
            return fs::metadata(journal)
                .and_then(|metadata| metadata.created().or_else(|_| metadata.modified()))
                .ok();
        };
        stale_runs.sort_by(|left, right| {
            return started(&right.journal)
                .cmp(&started(&left.journal))
                .then_with(|| right.journal.cmp(&left.journal));
        });
        return stale_runs;
    }

    pub(in crate::actions) fn cleanup_finished_pending_runs(&mut self)
    {
        let stale_runs = self.stale_runs_newest_first();
        if stale_runs.is_empty()
        {
            return;
        }

        let mut cleaned: usize = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            match self.cleanup_journal(&record.journal)
            {
                Ok(()) => cleaned = cleaned.saturating_add(1),
                Err(err) => {
                    first_error = Some(err);
                    break;
                }
            }
        }
        self.refresh_pending_runs();
        self.status = match first_error {
            Some(err) => format!("auto-cleaned {cleaned} finished runs; then failed: {err}"),
            None => format!("auto-cleaned {cleaned} finished runs"),
        };
    }
}

impl ManagerWindow
{

    /// Release the run context once the exit cleanup has succeeded.
    pub(in crate::actions) fn record_cleanup_after_exit(&mut self)
    {
            self.pending_journal = None;
            // Cleanup is done; release the session-long run lock.
            self.active_run = None;
            self.refresh_pending_runs();
            self.status = "game exited; cleaned temporary files".to_string();

    }
}

impl ManagerWindow
{

    pub(crate) fn request_cleanup_selected(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back the selected run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanSelectedRun });
    }
}

impl ManagerWindow
{

    pub(crate) fn request_cleanup_record(&mut self, record: PendingRunRecord)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back this run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanRunRecord(record) });
    }
}

impl ManagerWindow
{

    pub(crate) fn request_cleanup_finished(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean finished runs".to_string(), message: "Roll back every finished run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean finished".to_string(), action: ConfirmAction::CleanFinishedRuns });
    }
}
