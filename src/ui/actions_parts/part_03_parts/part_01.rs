/// A clashing package name is first suffixed with two; diff and candidate
/// lists are capped for display.
const FIRST_SUFFIX: usize = 2;
const PATH_LIST_LIMIT: usize = 10;
const CANDIDATE_LIST_LIMIT: usize = 12;
use crate::workspace::ProfileRootEnabledState;
pub(super) struct ProfileRootToggle<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) state: ProfileRootEnabledState,
}

pub(super) struct ProfileRootTargetEdit<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) target: &'a str,
}

impl SanAndreasModUi
{
    pub(super) fn refresh_pending_runs(&mut self)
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
            self.tab = crate::ui::state::UiTab::Run;
            self.recovery_focus_applied = true;
        }
    }

    pub(super) fn tick_pending_run_watcher(&mut self)
    {
        self.poll_game_child();
        if self.last_pending_watch.elapsed() < crate::settings::pending_run_watch_interval()
        {
            return;
        }
        self.last_pending_watch = Instant::now();
        self.cleanup_finished_pending_runs();
    }

    pub(super) fn poll_game_child(&mut self)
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
    fn handle_game_exit(&mut self, status: ExitStatus)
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
        let handed_off = crate::game_launch::is_ended_quickly(launched_for)
            || !crate::game_launch::running_install_programs(&game_root).is_empty();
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
        if let Some(journal) = journal
        {
            match self.cleanup_journal(&journal)
            {
                Ok(())=> self.record_cleanup_after_exit(),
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
    fn record_run_exit_outcome(&mut self, status: ExitStatus)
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

    fn selected_pending_run(&self) -> Option<PendingRunRecord>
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

    fn is_pending_run_running(&mut self, record: &PendingRunRecord) -> bool
    {
        self.poll_game_child();
        if self.game_child.is_some()
        {
            return true;
        }
        return record.status == PendingRunStatus::Running
            || is_running_pending_run_process(&self.game_root(), record);
    }

    fn has_unsafe_pending_runs_for_launch(&self) -> bool
    {
        return self.pending_runs
            .iter()
            .any(|record| !self.is_pending_run_current_session_running(record));
    }

    fn is_pending_run_current_session_running(&self, record: &PendingRunRecord) -> bool
    {
        return is_pending_run_match_for_current_session(
            record,
            self.game_child.as_ref().map(|child| child.id()),
        );
    }

    pub(super) fn pending_cleanup_summary(&self) -> Option<String>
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

    fn count_pending_status(&self, status: PendingRunStatus) -> usize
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
    fn cleanup_journal(&mut self, journal: &Path) -> Result<(), AppError>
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
    fn stale_runs_newest_first(&mut self) -> Vec<PendingRunRecord>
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

    fn cleanup_finished_pending_runs(&mut self)
    {
        let stale_runs = self.stale_runs_newest_first();
        if stale_runs.is_empty()
        {
            return;
        }

        let mut cleaned = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            match self.cleanup_journal(&record.journal)
            {
                Ok(()) => cleaned += 1,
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
include!("part_03_impl01_01.rs");
include!("part_03_impl01_02.rs");
include!("part_03_impl01_03.rs");
include!("part_03_impl01_04.rs");
include!("part_03_impl01_05.rs");
include!("part_03_impl01_06.rs");
include!("part_03_impl01_07.rs");
include!("part_03_impl01_08.rs");
include!("part_03_impl01_09.rs");
include!("part_03_impl01_10.rs");
include!("part_03_impl01_11.rs");
include!("part_03_impl01_12.rs");
include!("part_03_impl01_13.rs");
include!("part_03_impl01_14.rs");
include!("part_03_impl01_15.rs");
include!("part_03_impl01_16.rs");
include!("part_03_impl01_17.rs");
include!("part_03_impl01_18.rs");
include!("part_03_impl01_19.rs");
include!("part_03_impl01_20.rs");
include!("part_03_impl01_21.rs");
include!("part_03_impl01_22.rs");
include!("part_03_impl01_23.rs");
include!("part_03_impl01_24.rs");
include!("part_03_impl01_25.rs");
include!("part_03_impl01_26.rs");
include!("part_03_impl01_27.rs");
include!("part_03_impl01_28.rs");
include!("part_03_impl01_29.rs");

impl SanAndreasModUi
{
    pub(super) fn import_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let profile = self.selected_profile.to_owned();
        let game_root = self.game_root();
        let include_all_options = self.inputs.include_all_options;
        // Process-local password for encrypted archives; never persisted.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Extraction + copy into the library can be slow; run it off the UI thread.
        self.spawn_task(ctx, "importing package", move || {
            let options = CommandOptions {
                game_root: game_root.clone(),
                profile,
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            // Serialize with runs/cleanup so an import cannot race a materialize.
            let import_result = acquire_run_lock(&game_root)
                .and_then(|_lock| {
                    import_package_with_options(
                        &package,
                        &options,
                        if include_all_options
                        {
                            OptionSelection::IncludeAll
                        }
                        else
                        {
                            OptionSelection::DeclaredOnly
                        },
                        RootRefresh::Keep,
                    )
                });
            TaskResult::Import(import_result)
        });
    }
}
include!("part_03_impl02_01.rs");
include!("part_03_impl02_02.rs");
include!("part_03_impl02_03.rs");
include!("part_03_impl02_04.rs");
include!("part_03_impl02_05.rs");
include!("part_03_impl02_06.rs");
include!("part_03_impl02_07.rs");
include!("part_03_impl02_08.rs");
include!("part_03_impl02_09.rs");
include!("part_03_impl02_10.rs");
include!("part_03_impl02_11.rs");
include!("part_03_impl02_12.rs");
include!("part_03_impl02_13.rs");
include!("part_03_impl02_14.rs");
include!("part_03_impl02_15.rs");
include!("part_03_impl02_16.rs");
include!("part_03_impl02_17.rs");
include!("part_03_impl02_18.rs");
include!("part_03_impl02_19.rs");
include!("part_03_impl02_20.rs");
include!("part_03_impl02_21.rs");
include!("part_03_impl02_22.rs");
include!("part_03_impl02_23.rs");
include!("part_03_impl02_24.rs");
include!("part_03_impl02_25.rs");
include!("part_03_impl02_26.rs");
include!("part_03_impl02_27.rs");
include!("part_03_impl02_28.rs");
include!("part_03_impl02_29.rs");
include!("part_03_impl02_30.rs");
include!("part_03_impl02_31.rs");
include!("part_03_impl02_32.rs");
include!("part_03_impl02_33.rs");
include!("part_03_impl02_34.rs");
include!("part_03_impl02_35.rs");
include!("part_03_impl02_36.rs");
include!("part_03_impl02_37.rs");
include!("part_03_impl02_38.rs");
include!("part_03_impl02_39.rs");
include!("part_03_impl02_40.rs");
include!("part_03_impl02_41.rs");
include!("part_03_impl02_42.rs");
include!("part_03_impl02_43.rs");
include!("part_03_impl02_44.rs");
include!("part_03_impl02_45.rs");
include!("part_03_impl02_46.rs");

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
