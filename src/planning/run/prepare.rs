//! Preparing a run: materializing a profile, and when asked launching the game, waiting, recording the outcome and rolling back.

use super::managed_launch::{
    HandoffWait, RunOutcomeContext, finish_launched_run, game_executable, interpret_launch_status,
    launch_game_and_wait_from_arguments, record_run_outcome, wait_for_handoff,
};
use super::materialization::materialize_profile_for_run_inner;
use super::abandoned_runs::recover_abandoned_runs;
use crate::workspace::RunSnapshot;
use super::{Serialize, log_warn, log_info, ResolvedSavePolicy, Path, AppError, preflight_profile, ForceMode, launch_variant, profile_launch_executable, game_executable_path_for_launch, profile_launch_settings, acquire_run_lock, Activation, add_modloader_profile_argument, unix_now, Instant, GameLaunch};

/// How `prepare-run` should behave. Materializing without launching is the
/// default: the user launches the game from Steam or the manager UI, then
/// `cleanup-run` restores the manual install. `launch: true` preserves the
/// manager-run workflow: launch, wait, record the outcome, then roll back.
#[derive(Clone, Debug)]
pub(crate) struct PrepareRunOptions
{
    pub(crate) launch: bool,
    pub(crate) modloader_profile: bool,
    /// Write `[Folder.Config] Profile = SAMM_<profile>` into the journaled
    /// `modloader.ini` so a plain Steam launch activates the managed profile.
    pub(crate) activate: bool,
    /// Run even when preflight finds review/compat blockers; each override is
    /// recorded in the journal.
    pub(crate) force: bool,
    /// Take an automatic save snapshot with this policy once the profile is in
    /// place and before the game starts. Which files it takes is settled before
    /// anything is copied, so a save strategy that cannot say refuses the run.
    /// `None` (the default) takes none.
    pub(crate) save_policy: Option<ResolvedSavePolicy>,
    /// Arguments a verified single-player launch requires (from the profile's
    /// online policy); empty for ordinary launches.
    pub(crate) offline_launch_args: Vec<String>,
}

impl Default for PrepareRunOptions
{
    fn default() -> Self
    {
        return Self {
            launch: false,
            modloader_profile: true,
            activate: false,
            force: false,
            save_policy: None,
            offline_launch_args: Vec::new(),
        };
    }
}

/// What a `prepare-run` did, for machine-readable callers: the CLI's `--json`
/// output and tools driving the manager (xvpe, watch scripts). A materializing
/// run leaves the journal for `cleanup-run`; a launching run rolls it back.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PrepareRunReport
{
    pub(crate) profile: String,
    pub(crate) journal: String,
    /// Blockers the run proceeded past because of `--force`.
    pub(crate) overrides: Vec<String>,
    pub(crate) launched: bool,
    /// Arguments the game was launched with; empty when only materializing.
    pub(crate) launch_args: Vec<String>,
    /// For a run left for the user to launch: the arguments the game must
    /// start with for `ModLoader` to apply the run's priorities and ignore
    /// lists (`-modprof SAMM_<profile>`). Empty when the run launched the
    /// game, activated its `ModLoader` profile, or wrote none.
    pub(crate) modloader_launch_args: Vec<String>,
}

pub(crate) fn prepare_run(
    game_root: &Path,
    profile_name: &str,
    options: PrepareRunOptions,
) -> Result<PrepareRunReport, AppError>
{
    use super::super::rollback::{RollbackOptions, rollback_journal_with_options};
    let _packages = crate::planning::hold_packages();
    // The lock comes first so a launch can take out runs an earlier session
    // left behind before preflight judges the folder, and it is held to the
    // end of the launch so nothing else touches the game folder meanwhile.
    let _run_lock = acquire_run_lock(game_root)?;
    if options.launch
    {
        recover_abandoned_runs(game_root)?;
    }
    let preflight = preflight_profile(game_root, profile_name, ForceMode::from_force(options.force))?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    // Resolve the launch target before copying anything: a profile bound to a
    // variant or launcher this install does not have would otherwise materialize
    // the whole profile and only then fail to launch. The resolved choice is
    // reused for the launch below.
    let launch_target = if options.launch
    {
        let variant = launch_variant(game_root, profile_name, crate::settings::selected_variant())?;
        let fallback_launcher = profile_launch_executable(game_root, profile_name)?;
        let launcher = crate::settings::selected_launcher()
            .map(str::to_string)
            .or(fallback_launcher);
        if game_executable_path_for_launch(game_root, variant.as_deref(), launcher.as_deref())?
            .is_none()
        {
            return Err(AppError::Usage(format!(
                "game executable not found under {}",
                game_root.display()
            )));
        }
        Some((variant, launcher))
    }
    else
    {
        None
    };
    // Hold the run lock across materialization *and* the managed launch, so a
    // second prepare/cleanup cannot touch the game folder while the game runs.
    // Read the launch settings before copying anything, like the launch target:
    // a failure once the mods are in place would leave the folder modded.
    let launch_settings = if options.launch
    {
        Some(profile_launch_settings(game_root, profile_name)?)
    }
    else
    {
        None
    };
    let save_snapshot = options.save_policy.as_ref().map(RunSnapshot::settle).transpose()?;
    let journal_path = materialize_profile_for_run_inner(
        game_root,
        profile_name,
        if options.activate
        {
            Activation::Activate
        }
        else
        {
            Activation::LeaveInactive
        },
        &preflight.overrides,
    )?;
    // The materialization recorded the run in the deploy history before it
    // copied anything, so a run that dies part way is still known to be in
    // the game folder; a launched run below is rolled back and records that.
    // Capture the saves now: preflight passed, materialization succeeded, and the
    // game has not started, so the snapshot reflects the state the game will
    // resume from and a failed prepare cannot consume retention.
    if let Some(snapshot) = &save_snapshot
    {
        snapshot.take(game_root, profile_name, "prepare-run");
    }
    if !options.launch
    {
        // The run wrote its ModLoader settings into a managed profile that
        // only `-modprof` (or `--activate`) makes ModLoader use; started any
        // other way, the game loads the mods by ModLoader's own profile.
        let mut modloader_launch_args = Vec::new();
        if options.modloader_profile && !options.activate
        {
            add_modloader_profile_argument(game_root, profile_name, &mut modloader_launch_args);
        }
        if !modloader_launch_args.is_empty()
        {
            log_warn!(
                "start the game with `{}` for the loader to apply this run's priorities and ignore lists, or rerun with --activate to make it the loader's active profile",
                modloader_launch_args.join(" ")
            );
        }
        log_info!(
            "run prepared; launch the game, then restore with `sa-mod-manager cleanup-run {}`",
            journal_path.display()
        );
        return Ok(PrepareRunReport {
            profile: profile_name.to_string(),
            journal: journal_path.display().to_string(),
            overrides: preflight.overrides,
            launched: false,
            launch_args: Vec::new(),
            modloader_launch_args,
        });
    }
    let (mut launch_args, launch_env) = launch_settings.unwrap_or_default();
    launch_args.extend(options.offline_launch_args);
    // Activate the manager-owned ModLoader profile written during materialize so
    // ModLoader applies this profile's per-folder priority natively for the run —
    // unless the user's own launch args already choose a ModLoader mode. `-nomods`,
    // `-mod`, and `-modprof` are mutually exclusive (nomods > modprof > mod), so a
    // second `-modprof` would be dead; respect the explicit choice instead.
    if options.modloader_profile
    {
        add_modloader_profile_argument(game_root, profile_name, &mut launch_args);
    }
    let started_unix = unix_now();
    let launched = Instant::now();
    // The variant and launcher were resolved and validated before materializing.
    let (launch_variant, launch_launcher) = launch_target.unwrap_or_default();
    let status_result = launch_game_and_wait_from_arguments(GameLaunch {
        game_root,
        variant: launch_variant.as_deref(),
        launcher: launch_launcher.as_deref(),
        args: &launch_args,
        env: &launch_env,
    });
    // A launcher, or a game Steam or the Rockstar launcher restarts, hands the
    // game to another process and exits; the run stays until that one closes.
    // A game that crashed handed nothing off: waiting out the hand-off grace
    // left 45 seconds with nothing on screen after a start-up crash, until the
    // launch was stopped before it could clean up.
    let wait = if status_result.as_ref().is_ok_and(|status| !crate::game_launch::is_crash_exit(*status))
    {
        HandoffWait::Wait
    }
    else
    {
        HandoffWait::Skip
    };
    let program = game_executable(game_root, launch_variant.as_deref(), launch_launcher.as_deref())
        .ok()
        .and_then(|executable| executable.file_name().map(|name| name.to_string_lossy().to_string()));
    wait_for_handoff(wait, game_root, launched, program.as_deref());
    // Record how the launch actually went before rolling the run back, so a
    // failed launch is distinguishable from a real play session in telemetry.
    let outcome_context = RunOutcomeContext {
        game_root,
        journal_path: &journal_path,
        profile_name,
        launch_args: &launch_args,
        started_unix,
    };
    record_run_outcome(outcome_context, &status_result);
    let is_game_failure = matches!(&status_result, Ok(status) if !status.success());
    let launch_result = interpret_launch_status(status_result).map_err(|game| {
        // A crash or hang the game itself ended with: name an injector that
        // ran in it, which no run or cleanup touches.
        let note = is_game_failure
            .then(|| crate::workspace::special_k_session_note(game_root, started_unix))
            .flatten();
        return match note
        {
            Some(note) => AppError::Usage(format!("{game}; {note}")),
            None => game,
        };
    });
    let rollback_result = rollback_journal_with_options(
        &journal_path,
        game_root,
        RollbackOptions::after_play(),
    );
    let report = PrepareRunReport {
        profile: profile_name.to_string(),
        journal: journal_path.display().to_string(),
        overrides: preflight.overrides,
        launched: true,
        launch_args,
        modloader_launch_args: Vec::new(),
    };
    finish_launched_run(launch_result, rollback_result, &journal_path)?;
    return Ok(report);
}
