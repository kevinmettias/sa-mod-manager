use crate::prelude::*;

/// Milliseconds per second for a duration display.
const MILLIS_PER_SECOND: u64 = 1000;

use super::content::{
    ModLoaderManagedProfileRender, effective_install_roots, modloader_active_profile,
    modloader_folder_from_target,
    modloader_managed_profile_name, modloader_priority_limit, render_modloader_managed_profile,
    set_folder_config_profile, spread_priority,
};
use super::copy_journal::{
    winner_destination_key,
    CopyPolicy, WinnerFiles, WinnerProvides, apply_copy_tree_with_journal_and_policy,
    apply_generated_bytes_with_journal, sync_journal, write_journal_preamble,
};

use super::transaction_claim::{ClaimedTransaction, claim_transaction, create_claimed_journal};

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
    /// Take an automatic save snapshot with this policy after preflight and
    /// launch-target checks pass but before anything is materialized or the
    /// game starts. `None` (the default) takes none.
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
pub(crate)     use super::rollback::{RollbackOptions, rollback_journal_with_options};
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
    let _run_lock = acquire_run_lock(game_root)?;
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
    if let Some(policy) = &options.save_policy
    {
        if let Err(err) = snapshot_saves(game_root, profile_name, policy, "prepare-run")
        {
            log_warn!("save snapshot failed (continuing): {err}");
        }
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
                "start the game with `{}` for ModLoader to apply this run's priorities and ignore lists, or rerun with --activate to make it ModLoader's active profile",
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
    let wait = if status_result.is_ok()
    {
        HandoffWait::Wait
    }
    else
    {
        HandoffWait::Skip
    };
    wait_for_handoff(wait, game_root, launched);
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
    let launch_result = interpret_launch_status(status_result);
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

/// Whether a successful launch still needs the handed-off process watched.
enum HandoffWait
{
    Wait,
    Skip,
}

fn launch_game_and_wait_from_arguments(
    request: GameLaunch<'_>,
) -> Result<ExitStatus, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        args,
        env,
    } = request;
    let exe = game_executable(game_root, variant, launcher)?;
    let status = Command::new(&exe)
        .current_dir(game_root)
        .args(args)
        .envs(env)
        .status()?;
    return Ok(status);
}

struct RunOutcomeContext<'a>
{
    game_root: &'a Path,
    journal_path: &'a Path,
    profile_name: &'a str,
    launch_args: &'a [String],
    started_unix: u64,
}
fn game_executable(
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<PathBuf, AppError>
{
    return game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    });
}

/// Wait for a handed-off game when the launch itself succeeded.
fn wait_for_handoff(wait: HandoffWait, game_root: &Path, launched: Instant)
{
    if matches!(wait, HandoffWait::Wait)
    {
        crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed());
    }
}

fn record_run_outcome(
    context: RunOutcomeContext<'_>,
    status_result: &Result<ExitStatus, AppError>,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = match status_result {
        Ok(status) if status.success() => (RUN_RESULT_SUCCESS, status.code()),
        Ok(status) => (RUN_RESULT_GAME_ERROR, status.code()),
        Err(_) => (RUN_RESULT_LAUNCH_FAILED, None),
    };
    let outcome = RunOutcome {
        version: 1,
        txid: txid_from_journal(context.journal_path),
        profile: context.profile_name.to_string(),
        result: result.to_string(),
        exit_code,
        duration_ms: Some(
            finished_unix
                .saturating_sub(context.started_unix)
                .saturating_mul(MILLIS_PER_SECOND),
        ),
        launch_args: context.launch_args.to_vec(),
        started_unix: context.started_unix,
        finished_unix,
    };
    // Telemetry is best-effort: a failed write must not fail the run itself.
    if let Err(err) = write_run_outcome(&state_directory(context.game_root), &outcome)
    {
        log_warn!("could not record run outcome: {err}");
    }
}

/// Map a finished launch to the run's result. A non-zero game exit and a spawn
/// failure both surface as errors, matching the previous behavior.
fn interpret_launch_status(status_result: Result<ExitStatus, AppError>) -> Result<(), AppError>
{
    return match status_result
    {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(AppError::Usage(format!(
            "game exited with status: {status}"
        ))),
        Err(err) => Err(err),
    };
}

/// A launched run reports both outcomes. A failed game and a failed cleanup
/// are independent, and the cleanup failure is the one that leaves the game
/// folder modded, so it is never hidden behind the game's own error; it names
/// the journal a later `cleanup-run` retries.
fn finish_launched_run(
    launch: Result<(), AppError>,
    rollback: Result<(), AppError>,
    journal_path: &Path,
) -> Result<(), AppError>
{
    let Err(cleanup) = rollback else {
        return launch;
    };
    let failed_cleanup = format!(
        "cleanup of the run failed and the game folder still has its files; resolve the cause, then retry with `cleanup-run {}`",
        journal_path.display()
    );
    return Err(match launch
    {
        Ok(()) => cleanup.context(failed_cleanup),
        Err(game) => cleanup.context(format!("{game}; {failed_cleanup}")),
    });
}

#[cfg(test)]
pub(crate) fn materialize_profile_for_run(
    game_root: &Path,
    profile_name: &str,
) -> Result<PathBuf, AppError>
{
    return materialize_profile_for_run_preflighted_with_force(
        game_root,
        profile_name,
        Activation::LeaveInactive,
        ForceMode::Unforced,
    );
}

/// Materialize after preflight **without** acquiring the run lock. The caller
/// must already hold one (the UI keeps it for the whole game session). `force`
/// turns blockers into journaled overrides, like `prepare-run --force`.
pub(crate) fn materialize_profile_for_run_preflighted_with_force(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    force: ForceMode,
) -> Result<PathBuf, AppError>
{
    let preflight = preflight_profile(game_root, profile_name, force)?;
    if preflight.is_blocked()
    {
        return Err(AppError::Usage(preflight.blocker_message()));
    }
    return materialize_profile_for_run_inner(game_root, profile_name, activate, &preflight.overrides);
}

#[cfg(test)]
// scope: allow: a test-only hook, set by the test that exercises the failure path and read on the same thread
thread_local! {
    /// Test-only: fail the step that follows the mod copies, standing in for
    /// an I/O error there (a full disk while journaling, a lost handle).
    // this is a test-only hook read once per step, and a Cell is the lightest state a static can hold
    static FAIL_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test-only: die after the mod copies, as a killed process or a machine
    /// going down does: nothing after this point runs, a rollback included.
    // this is a test-only hook read once per step, and a Cell is the lightest state a static can hold
    static CRASH_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A no-op outside tests; see [`FAIL_AFTER_COPY`].
fn after_copy_failpoint() -> Result<(), AppError>
{
    #[cfg(test)]
    // this is a test-only hook read once per step, and a Cell is the lightest state a static can hold
    if FAIL_AFTER_COPY.with(std::cell::Cell::get)
    {
        return Err(AppError::Tool("injected failure after the mod copies".to_string()));
    }
    #[cfg(test)]
    // this is a test-only hook read once per step, and a Cell is the lightest state a static can hold
    if CRASH_AFTER_COPY.with(std::cell::Cell::get)
    {
        // rust-panic: allow: a test-only stand-in for the process dying here
        // error-type: allow: the fixture injects the process crash the caller is testing
        panic!("injected crash after the mod copies");
    }
    return Ok(());
}
