//! Running a managed save-session launch in a worker, recording its native outcome and showing the report.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ActiveRun, ManagedBackend, ManagedLaunchOutcome,
    ManagedLaunchReport, ManagedLaunchRequest,
    NativeLaunchSettings, SanAndreasModUi,
};
use super::{log_warn, Path, unix_now, RUN_RESULT_SUCCESS, RUN_RESULT_GAME_ERROR, RunOutcome, MILLISECONDS_PER_SECOND, write_run_outcome, state_directory, PathBuf, ManagedLaunchTarget, AppError, SaveRootSource, prepare_environment_for_launch, run_managed_save_session, BeginSaveSession, launch_environment_with_pid_hook, LaunchWait, record_session_game_pid, record_session_game_exit, materialize_and_launch_profile, LaunchProfileRequest, ErrorContext, cleanup_journal_for_game_root};

/// Record the outcome of a managed native run. A blocking managed launch does
/// not populate `game_child`, so the worker writes the outcome before cleanup.
pub(in crate::ui::actions) fn record_native_run_outcome(
    game_root: &Path,
    active: &ActiveRun,
    status: &std::process::ExitStatus,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = if status.success()
    {
        (RUN_RESULT_SUCCESS, status.code())
    }
    else
    {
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
    if let Err(err) = write_run_outcome(&state_directory(game_root), &outcome)
    {
        log_warn!("could not record native run outcome: {err}");
    }
}

/// A managed launch to run: its profile, save set, adapter and roots.
pub(in crate::ui::actions) struct ManagedLaunchPlan
{
    pub(in crate::ui::actions) profile: String,
    pub(in crate::ui::actions) save_set: String,
    pub(in crate::ui::actions) adapter: Option<String>,
    pub(in crate::ui::actions) roots: Vec<(String, PathBuf)>,
    pub(in crate::ui::actions) target: ManagedLaunchTarget,
}

impl SanAndreasModUi
{

    /// Show the finished managed launch and its save-session outcome.
    pub(in crate::ui::actions) fn show_managed_launch(&mut self, report: &ManagedLaunchReport)
    {
        let mut status = match &report.launch
        {
            Ok(ManagedLaunchOutcome::Environment(launch)) => {
                format!("isolated environment exited (pid {})", launch.pid)
            }
            Ok(ManagedLaunchOutcome::Native { pid, exit_code }) => format!(
                "native run exited (pid {pid}{})",
                exit_code
                    .map(|code| format!(", exit {code}"))
                    .unwrap_or_default()
            ),
            Err(err) => format!("managed launch failed: {err}"),
        };
        match &report.ended
        {
            Ok(ended) =>
            {
                status.push_str(&format!(
                    "; save set {} captured {}{}{}",
                    ended.save_set,
                    ended.captured_revision,
                    if ended.live_restored
                    {
                        " and the previous live saves were restored"
                    }
                    else
                    {
                        ""
                    },
                    ended
                        .save_diff
                        .as_ref()
                        .map(|diff| format!(
                            " ({} added, {} changed, {} removed save file(s){})",
                            diff.added,
                            diff.changed,
                            diff.removed,
                            match (&diff.from_save, &diff.to_save) {
                                (Some(before), Some(after)) =>
                                    format!(
                                        "; money {} → {}, missions {} → {}",
                                        before
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .money
                                            .map(|money| format!("${money}"))
                                            .unwrap_or_else(|| "?".to_string()),
                                        before
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string()),
                                        after
                                            .missions
                                            .map(|missions| missions.to_string())
                                            .unwrap_or_else(|| "?".to_string())
                                    ),
                                _ => String::new(),
                            }
                        ))
                        .unwrap_or_default()
                ));
            }
            Err(err) =>
            {
                status.push_str(&format!(
                    "; the save session could not be finalized: {err}"
                ));
            }
        }
        for warning in &report.warnings
        {
            status.push_str(&format!("; warning: {warning}"));
        }
        let failed = report.launch.is_err() || report.ended.is_err();
        self.launch.last_outcome = Some(status.clone());
        if failed
        {
            self.record_error(AppError::Tool(status));
        }
        else
        {
            self.status = status;
            self.last_error = None;
        }
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_environment();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn start_managed_launch(
        &mut self,
        ctx: &egui::Context,
        request: ManagedLaunchRequest,
    )
    {
        let game_root = self.game_root();
        let profile = request.profile;
        let profile_name = profile.clone();
        let save_set = request.save_set;
        let save_set_label = save_set.clone();
        let adapter = request.adapter;
        let roots = request.roots;
        let accept_external = request.accept_external;
        let allow_cloud = request.allow_cloud;
        let warnings = request.warnings;
        let status_warnings = warnings.clone();
        let backend = request.backend;
        let native = request.native;
        let status_subject = match backend
        {
            ManagedBackend::Environment =>
            {
                format!("the isolated environment for {profile_name}")
            }
            ManagedBackend::Native => format!("{profile_name} natively"),
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ManagedLaunchReport, AppError> {
                let sources: Vec<SaveRootSource<'_>> = roots
                    .iter()
                    .map(|(label, path)| SaveRootSource {
                        label: label.as_str(),
                        path: path.as_path(),
                    })
                    .collect();
                match backend
                {
                    ManagedBackend::Environment =>
                    {
                        // Read now, not from the status the window last showed,
                        // which can be another profile's.
                        prepare_environment_for_launch(&game_root, &profile)?;
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "environment",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                let report = launch_environment_with_pid_hook(
                                    &game_root,
                                    &profile,
                                    LaunchWait::Wait,
                                    |pid| {
                                        record_session_game_pid(
                                            &game_root,
                                            session_id,
                                            pid,
                                        )
                                    },
                                )?;
                                record_session_game_exit(
                                    &game_root,
                                    session_id,
                                    report.exit_code.map(i64::from),
                                );
                                Ok(report)
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(ManagedLaunchOutcome::Environment),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                    ManagedBackend::Native =>
                    {
                        let native = native.unwrap_or_default();
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "native",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                return run_native_session_launch(&game_root, &profile, &native, session_id);
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(|(pid, exit_code)| {
                                ManagedLaunchOutcome::Native {
                                    pid,
                                    exit_code,
                                }
                            }),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                }
            })();
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.managed = Some(receiver);
        let mut status = format!(
            "launching {status_subject} with managed saves ({save_set_label})…"
        );
        if !status_warnings.is_empty()
        {
            status.push_str(&format!(" warning: {}", status_warnings.join("; ")));
        }
        self.status = status;
    }
}

/// One native launch inside a managed save session: materialize the profile,
/// start the game, wait for it (and any game it handed off to), and clean the
/// run up. Returns the launched
/// process id and its exit code.
pub(in crate::ui::actions) fn run_native_session_launch(
    game_root: &Path,
    profile: &str,
    native: &NativeLaunchSettings,
    session_id: &str,
) -> Result<(u32, Option<i32>), AppError>
{
    let (active, mut child) = materialize_and_launch_profile(LaunchProfileRequest {
        game_root,
        profile,
        activate: native.activate,
        variant: native.variant.as_deref(),
        force: native.force,
    })?;
    let launched = std::time::Instant::now();
    let pid = child.id();
    if let Err(err) = record_session_game_pid(game_root, session_id, pid)
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }
    let status = child
        .wait()
        .with_context(|| format!("wait for game process {pid}"))?;
    record_session_game_exit(game_root, session_id, status.code().map(i64::from));
    record_native_run_outcome(game_root, &active, &status);
    // The process started may have handed the game off (a launcher, a game
    // Steam or the Rockstar launcher restarts) and exited while the game runs
    // on; its mods stay until that game has closed too.
    let program = crate::workspace::read_session(game_root, session_id)
        .ok()
        .and_then(|session| session.game.program);
    crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed(), program.as_deref());
    let cleanup = cleanup_journal_for_game_root(game_root, &active.journal);
    drop(active);
    cleanup?;
    return Ok((pid, status.code()));
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn poll_managed_launch(&mut self)
    {
        let Some(receiver) = self.launch.managed.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report))=> self.show_managed_launch(&report),
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.managed = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the managed environment launch ended unexpectedly".to_string(),
                ));
            }
        }
    }
}
