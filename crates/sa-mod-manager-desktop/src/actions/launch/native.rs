//! Native Play: run the selected target, materialize and launch the profile under the run lock, and hand Play back to a Steam launch prompt.

use eframe::egui;
use super::super::super::window::{
    ActiveRun, LaunchSaveSet, ManagerWindow, PlayAsked, SteamHandoff,
    TaskResult,
};
use crate::workspace::steam_play::play_through_steam;
use super::{log_warn, launch_external_tool_from_arguments, PathBuf, DeploymentMode, CowBuildOptions, ForceMode, rebuild_environment_with_options, build_environment_with_options, launch_environment, LaunchWait, set_active_profile, AppError, profile_launch_settings, profile_online_policy, online_launch_gate, profile_variant, profile_launch_executable, game_executable_path_for_launch, acquire_run_lock, Path, BTreeMap, RunLock, materialize_profile_for_run_preflighted_with_force, Activation, remember_pending_run, rollback_journal, resolve_save_policy, SavePolicyOverrides, unix_now, launch_game_executable_with_launcher, GameLaunch, txid_from_journal, forget_pending_run, RunOutcome, RUN_RESULT_LAUNCH_FAILED, MILLISECONDS_PER_SECOND, write_run_outcome, state_directory};

impl ManagerWindow
{
    /// Run the selected target: index 0 plays the current profile (materialize +
    /// launch + cleanup), any other index launches that external tool directly.
    pub(crate) fn run_selected_target(&mut self, ctx: &egui::Context)
    {
        let Some(tool_index) = self.selected_run_target.checked_sub(1) else
        {
            self.launch_selected_profile(ctx);
            return;
        };
        let Some(tool) = self.executables.get(tool_index).cloned() else {
            self.selected_run_target = 0;
            return;
        };
        match launch_external_tool_from_arguments(&PathBuf::from(&tool.path), &tool.arg_list())
        {
            Ok(_child) => {
                // The tool runs detached; we neither wait on nor clean up after it.
                self.last_error = None;
                self.status = format!("launched tool: {}", tool.name);
            }
            Err(err) => self.record_error(err),
        }
    }

}

impl ManagerWindow
{
    pub(crate) fn launch_selected_profile(&mut self, ctx: &egui::Context)
    {
        self.refresh_pending_runs();
        if self.has_unsafe_pending_runs_for_launch()
        {
            self.tab = crate::state::UiTab::Run;
            self.status = "clean temporary files before playing another profile".to_string();
            return;
        }
        if self.game_child.is_some()
        {
            self.status = "game is already running for this manager session".to_string();
            return;
        }
        if self.is_game_running()
        {
            self.status = "the game is running already".to_string();
            return;
        }
        if self.steam_launcher().is_some()
        {
            self.hand_off_play_to_steam(ctx);
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.to_owned();
        if self.deployment_mode() == DeploymentMode::Vfs
        {
            self.start_vfs_launch(ctx);
            return;
        }
        if self.deployment_mode() == DeploymentMode::Environment
        {
            if self.try_request_managed_environment_launch(ctx)
            {
                return;
            }
            let (built, stale) = self
                .environment
                .as_ref()
                .filter(|(name, _)| name == &profile)
                .map(|(_, status)| (status.built, status.stale))
                .unwrap_or((false, false));
            if built && !stale
            {
                self.launch_environment_now();
                return;
            }
            let rebuild = built;
            let options = CowBuildOptions {
                force: ForceMode::from_force(self.force_preflight),
                ..CowBuildOptions::default()
            };
            let build_root = game_root.clone();
            let build_profile = profile.clone();
            self.spawn_task(ctx, "building and launching environment", move || {
                let built = if rebuild
                {
                    rebuild_environment_with_options(&build_root, &build_profile, options)
                }
                else
                {
                    build_environment_with_options(&build_root, &build_profile, options)
                };
                match built
                {
                    Ok(_) =>
                    {
                        let launched = launch_environment(
                            &build_root,
                            &build_profile,
                            LaunchWait::Detach,
                        );
                        TaskResult::EnvironmentLaunched(launched)
                    }
                    Err(err) => TaskResult::EnvironmentBuilt(Err(err)),
                }
            });
            return;
        }
        // Native launches are shared by default; choosing a set in the Saves
        // picker opts this launch into a managed session.
        if let LaunchSaveSet::Named(save_set) = self.save_panel.launch.clone()
        {
            self.try_request_native_managed_launch(ctx, save_set);
            return;
        }
        let activate = self.profile_panel.activate;
        let force = self.force_preflight;
        let variant = self.inputs.variant.trim().to_string();
        // Materialize (extract + copy) can be slow; run it off the UI thread.
        self.spawn_task(ctx, "preparing and launching", move || {
            let variant = if variant.is_empty() { None } else { Some(variant.as_str()) };
            let launch_result =
                materialize_and_launch_profile(LaunchProfileRequest {
        game_root: &game_root,
        profile: &profile,
        activate,
        variant,
        force,
    });
            TaskResult::Play(launch_result)
        });
    }

    /// Play in a window the Steam prompt opened: make the selected profile
    /// active and have the launcher that Steam ran start it. The launcher waits
    /// for the game, so Steam's session ends with the game, not with this window.
    pub(in crate::actions) fn hand_off_play_to_steam(&mut self, ctx: &egui::Context)
    {
        let Some(handoff) = self.steam_launcher().cloned() else {
            return;
        };
        let profile = self.selected_profile.clone();
        if let Err(err) = set_active_profile(&self.game_root(), &profile)
        {
            self.record_error(err);
            return;
        }
        match handoff.ask_to_play()
        {
            PlayAsked::Starts => self.status = format!("Steam starts `{profile}`; this window stays open"),
            PlayAsked::ByClosing =>
            {
                self.status = format!("closing so Steam launches `{profile}`");
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            PlayAsked::LauncherIsGone => match play_through_steam(&self.game_root())
            {
                Ok(()) => self.status = format!("Steam was asked to start the game; `{profile}` is its active profile"),
                Err(err) => self.record_error(err),
            },
        }
    }

    /// Mark a window the Steam launch prompt opened, so its Play hands the
    /// profile back to the prompt; see [`crate::UiOpener::SteamPrompt`].
    pub(crate) fn open_for_steam(&mut self, handoff: Option<SteamHandoff>)
    {
        if let Some(handoff) = &handoff
        {
            let then = if handoff.stays_open() { "and Steam launches it; this window stays open" } else { "closes this window, and Steam launches it" };
            self.status = format!("opened from Steam: Play makes the selected profile active, {then}");
        }
        self.steam_handoff = handoff;
    }

    pub(crate) fn apply_play(
        &mut self,
        result: Result<(ActiveRun, std::process::Child), AppError>,
    )
    {
        match result
        {
            Ok((active, child)) => self.after_play_started(active, child),
            Err(err) => {
                self.record_error(err);
                self.refresh_pending_runs();
            }
        }
    }
    pub(in crate::actions) fn after_play_started(&mut self, active: ActiveRun, child: std::process::Child)
    {
        let journal = active.journal.clone();
        // Who has the screen while the game runs, for the report of a crash.
        crate::game_launch::watch_game_focus(&self.game_root());
        self.use_launch_choice();
        self.pending_journal = Some(journal.clone());
        self.active_run = Some(active);
        self.game_child = Some(child);
        self.last_error = None;
        self.status = format!("playing profile; cleanup record {}", journal.display());
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
}

pub(in crate::actions) fn materialize_and_launch_profile(
    request: LaunchProfileRequest<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let LaunchProfileRequest {
        game_root,
        profile,
        activate,
        variant,
        force,
    } = request;
    let (mut launch_args, launch_env) = profile_launch_settings(game_root, profile)?;
    // Fail closed before materializing: a single-player profile needs a
    // verified offline launch, which the adapter either supplies or the gate
    // refuses.
    let online_policy = profile_online_policy(game_root, profile)?;
    let online_launch_gate_value = online_launch_gate(game_root, profile, online_policy);
    launch_args.extend(online_launch_gate_value?);
    let fallback_variant = profile_variant(game_root, profile)?;
    let variant = variant
        .map(str::to_string)
        .or(fallback_variant);
    let fallback_launcher = profile_launch_executable(game_root, profile)?;
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(fallback_launcher);
    // Fail before materializing when the chosen variant/launcher cannot resolve;
    // otherwise the whole profile is copied and only then the launch fails.
    if game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
        .is_none()
    {
        return Err(AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        )));
    }
    // Hold the run lock across materialization *and* the game session, matching
    // `prepare-run --launch`. The lock moves into ActiveRun on success.
    let run_lock = acquire_run_lock(game_root)?;
    // A run the shim or the command line left applied has no pending-run
    // record, so the Run tab's guard does not see it; under the lock no
    // managed launch owns it.
    crate::planning::recover_abandoned_runs(game_root)?;
    return launch_prepared_profile(PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    });
}

/// Everything a locked UI launch needs after the executable checks passed.
pub(in crate::actions) struct PreparedLaunch<'a>
{
    pub(in crate::actions) game_root: &'a Path,
    pub(in crate::actions) profile: &'a str,
    pub(in crate::actions) activate: bool,
    pub(in crate::actions) force: bool,
    pub(in crate::actions) launch_args: Vec<String>,
    pub(in crate::actions) launch_env: BTreeMap<String, String>,
    pub(in crate::actions) variant: Option<String>,
    pub(in crate::actions) launcher: Option<String>,
    pub(in crate::actions) run_lock: RunLock,
}

/// Materialize, record and launch under the run lock, moving the lock into the
/// active run on success.
pub(in crate::actions) fn launch_prepared_profile(
    prepared: PreparedLaunch<'_>,
) -> Result<(ActiveRun, std::process::Child), AppError>
{
    let PreparedLaunch {
        game_root,
        profile,
        activate,
        force,
        launch_args,
        launch_env,
        variant,
        launcher,
        run_lock,
    } = prepared;
    // Which saves this launch keeps a copy of is settled before anything is
    // copied: a save strategy that cannot say stops the launch here.
    let save_policy = resolve_save_policy(game_root, profile, &SavePolicyOverrides::default());
    let save_snapshot = crate::workspace::RunSnapshot::settle(&save_policy)?;
    let journal = materialize_profile_for_run_preflighted_with_force(
        game_root,
        profile,
        if activate
        {
            Activation::Activate
        }
        else
        {
            Activation::LeaveInactive
        },
        ForceMode::from_force(force),
    )?;
    let launch_args = launch_arguments_after_run(game_root, profile, launch_args);
    // Record the pending run first, before anything slower: it is how a later
    // session finds and cleans this run if this one dies. Without it the
    // materialization must not stay in the game folder untracked.
    if let Err(record_error) = remember_pending_run(game_root, &journal, None)
    {
        return Err(match rollback_journal(&journal, game_root)
        {
            Ok(()) => record_error.context("record the pending run; the profile was rolled back"),
            Err(rollback_error) => AppError::Usage(format!(
                "could not record the pending run ({record_error}) and the rollback also failed: {rollback_error}; journal: {}",
                journal.display()
            )),
        });
    }
    // The materialization already recorded the run in the deploy history.
    // Capture the saves before the session starts. The manual button exists, but
    // a launch must not depend on remembering it; the snapshot is taken only
    // after materialization succeeded, and unchanged saves reuse the newest one.
    save_snapshot.take(game_root, profile, "launch");
    let started_unix = unix_now();
    return match launch_game_executable_with_launcher(GameLaunch {
        game_root,
        variant: variant.as_deref(),
        launcher: launcher.as_deref(),
        args: &launch_args,
        env: &launch_env,
    })
    {
        Ok(child) => {
            // The game is running: never drop its handle (and the run lock)
            // over a failed record update. The record without a pid remains,
            // and this session keeps watching the child, which is what keeps
            // Clean from rolling back under the game.
            if let Err(err) = remember_pending_run(game_root, &journal, Some(child.id()))
            {
                log_warn!("could not record the game's pid for the pending run: {err}");
            }
            let active = ActiveRun {
                txid: txid_from_journal(&journal),
                journal,
                profile: profile.to_string(),
                launch_args,
                started_unix,
                _run_lock: Some(run_lock),
            };
            Ok((active, child))
        }
        Err(launch_error) => {
            // The executable never started: record a launch-failed outcome so
            // this rolled-back attempt is not later counted as a run.
            record_launch_failed_outcome(LaunchFailedOutcomeContext {
                game_root,
                journal: &journal,
                profile,
                launch_args: &launch_args,
                started_unix,
            });
            let rollback_result = rollback_journal(&journal, game_root)
                .and_then(|_| forget_pending_run(game_root, &journal));
            match rollback_result
            {
                Ok(()) => Err(launch_error),
                Err(rollback_error) => Err(AppError::Usage(format!(
                    "failed to launch game: {launch_error}; rollback also failed: {rollback_error}; journal: {}",
                    journal.display()
                ))),
            }
        }
    };
}

/// A profile to materialize and launch.
pub(in crate::actions) struct LaunchProfileRequest<'a>
{
    pub(in crate::actions) game_root: &'a Path,
    pub(in crate::actions) profile: &'a str,
    pub(in crate::actions) activate: bool,
    pub(in crate::actions) variant: Option<&'a str>,
    pub(in crate::actions) force: bool,
}

/// The arguments a UI launch passes once the run has materialized `profile`:
/// the managed ModLoader profile the run wrote is activated the same way
/// `prepare-run --launch` activates it.
pub(in crate::actions) fn launch_arguments_after_run(game_root: &Path, profile: &str, mut launch_args: Vec<String>) -> Vec<String>
{
    crate::planning::add_folder_loader_profile_argument(game_root, profile, &mut launch_args);
    return launch_args;
}

pub(in crate::actions) fn record_launch_failed_outcome(context: LaunchFailedOutcomeContext<'_>)
{
    let finished_unix = unix_now();
    let outcome = RunOutcome {
        version: 1,
        txid: txid_from_journal(context.journal),
        profile: context.profile.to_string(),
        result: RUN_RESULT_LAUNCH_FAILED.to_string(),
        exit_code: None,
        duration_ms: Some(
            finished_unix
                .saturating_sub(context.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: context.launch_args.to_vec(),
        started_unix: context.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(context.game_root), &outcome)
    {
        log_warn!("could not record launch-failed outcome: {err}");
    }
}

pub(in crate::actions) struct LaunchFailedOutcomeContext<'a>
{
    pub(in crate::actions) game_root: &'a Path,
    pub(in crate::actions) journal: &'a Path,
    pub(in crate::actions) profile: &'a str,
    pub(in crate::actions) launch_args: &'a [String],
    pub(in crate::actions) started_unix: u64,
}
