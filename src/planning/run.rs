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

/// Materialize the profile into a journaled run. Every step that can fail once
/// copying has begun rolls the run back, so an error never leaves the game
/// folder modded without a cleaned-up journal; `overrides` (preflight blockers
/// forced through) are recorded with the header, before anything is copied.
fn materialize_profile_for_run_inner(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    overrides: &[String],
) -> Result<PathBuf, AppError>
{
    ensure_gta_install(game_root)?;
    ensure_state(game_root)?;
    // A crashed permanent install leaves a half-applied folder and its lock.
    // A run over it would back up half-installed files as originals, and
    // recovering the install would then conflict with the run.
    if let Some(interrupted) = super::install_lock::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted and is not yet recovered; run `recover --game {}` before starting a run",
            interrupted.txid,
            game_root.display()
        )));
    }
    let profile = read_enabled_profile(game_root, profile_name)?;
    let run_state = create_run_state(game_root, profile_name)?;
    let mut journal = create_claimed_journal(&run_state.journal_path)?;
    write_run_journal_header(&mut journal, RunJournalHeader { txid: &run_state.txid, profile_name, game_root })?;
    for reason in overrides
    {
        writeln!(journal, "preflight_override={}", escape_value(reason))?;
    }
    // Record what this profile contained so a later run can be diffed against it.
    match profile_manifest_hash(game_root, profile_name)
    {
        Ok(hash) => writeln!(journal, "profile_manifest_hash={}", escape_value(&hash))?,
        Err(err) => log_warn!("could not hash profile manifest: {err}"),
    }
    // The run is recorded before anything is copied. The deploy history is how
    // gc, and the install, adopt, baseline and state-restore guards, know a run
    // is in the game folder, and a run that dies part way through copying is
    // just as much there. Any failure below rolls the run back, which records
    // that; a run this cannot record is never started.
    if let Err(err) = record_deploy_event(
        game_root,
        "prepared",
        profile_name,
        &run_state.journal_path,
    )
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err.context("record the run in the deploy history"),
        ));
    }

    let skip_files = profile_skip_files(&profile);
    let winners = extract_profile_winners(&profile.extra);
    let winner_provides =
        winner_provided_destinations(&profile.mods, game_root, &winners, &skip_files);
    let winner_rules = WinnerRules {
        claims: &winners,
        provides: &winner_provides,
    };
    let materialize_result = apply_profile_mods_for_run(
        &profile.mods,
        RunPaths { game_root, backup_root: &run_state.backup_root },
        &mut journal,
        RunRules { skip_files: &skip_files, winners: &winner_rules },
    );
    if let Err(err) = materialize_result
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }

    // Profile line patches run after every mod copy, so they edit the file that
    // actually won. The write is journaled like any other materialization.
    let patch_result = apply_profile_patches_for_run(
        &profile.extra,
        game_root,
        &run_state.backup_root,
        &mut journal,
    );
    if let Err(err) = patch_result
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }

    // Reflect the profile's load order into ModLoader's own per-folder priority,
    // so the order the user set actually governs which mod wins at runtime — for
    // sandboxed modloader mods, copy order into distinct folders decides nothing.
    // Journaled like any other write, so an ephemeral run's rollback restores the
    // prior modloader.ini.
    // ModLoader priorities are an SA-specific runtime mechanism; other games use
    // their own load-order/overlay strategies.
    let adapter = discover_install_at(game_root).map(|install| install.adapter);
    let sa_runtime = adapter
        .map(|adapter| adapter.has_sa_runtime_mechanics())
        .unwrap_or(false);
    if sa_runtime
    {
        let activate = activate.is_active();
        let priority_context = ModLoaderPriorityRunContext {
            entries: &profile.mods,
            profile_name,
            game_root,
            backup_root: &run_state.backup_root,
            activate,
        };
        if let Err(err) = write_modloader_priorities_for_run(priority_context, &mut journal)
        {
            return Err(rollback_failed_materialization(
                game_root,
                &run_state.journal_path,
                journal,
                err,
            ));
        }
    }

    if let Err(err) = sync_journal(&mut journal).and_then(|()| after_copy_failpoint())
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
    }
    if let Err(err) = super::hash_cache::flush_hash_cache(game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    log_info!("prepared ephemeral run: {profile_name}");
    log_info!("journal: {}", run_state.journal_path.display());
    return Ok(run_state.journal_path);
}

fn read_enabled_profile(game_root: &Path, profile_name: &str) -> Result<ProfileJson, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&profile_path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    validate_profile_mods(&profile)?;
    return Ok(profile);
}

/// One profile patch rendered against the file now at `dest`: the bytes to
/// write when it changed anything, in the file's own encoding. A run and an
/// environment build both render through here, so both deploy the same file.
pub(crate) struct RenderedProfilePatch
{
    pub(crate) content: Option<Vec<u8>>,
    pub(crate) applied: usize,
    pub(crate) unmatched: Vec<String>,
}

fn validate_profile_mods(profile: &ProfileJson) -> Result<(), AppError>
{
    let mut ids = BTreeSet::new();
    let mut configs = BTreeSet::new();
    for entry in &profile.mods
    {
        if !ids.insert(entry.id.clone())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` contains duplicate enabled mod id `{}`",
                profile.name, entry.id
            )));
        }
        let config = normalize_path(&entry.config.display().to_string());
        if !configs.insert(config.clone())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` contains duplicate enabled mod config `{config}`",
                profile.name
            )));
        }
        if !entry.config.exists()
        {
            return Err(AppError::Usage(format!(
                "profile `{}` references missing mod config for `{}`: {}",
                profile.name,
                entry.id,
                entry.config.display()
            )));
        }
    }
    return Ok(());
}

fn create_run_state(game_root: &Path, profile_name: &str) -> Result<RunApplyState, AppError>
{
    let ClaimedTransaction {
        txid,
        journal_path,
        backup_root,
    } = claim_transaction(game_root, &format!("run-{}", safe_name(profile_name)))?;
    return Ok(RunApplyState {
        txid,
        journal_path,
        backup_root,
    });
}

fn write_run_journal_header(journal: &mut fs::File, header: RunJournalHeader<'_>) -> Result<(), AppError>
{
    let txid = header.txid;
    let profile_name = header.profile_name;
    write_journal_preamble(journal, header.game_root)?;
    writeln!(journal, "txid={}", escape_value(txid))?;
    writeln!(journal, "profile={}", escape_value(profile_name))?;
    writeln!(journal, "mode=ephemeral-run")?;
    writeln!(journal, "created_unix={}", unix_now())?;
    return Ok(());
}

fn apply_profile_mods_for_run(
    entries: &[ProfileModEntry],
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
    } = paths;
    let RunRules {
        skip_files,
        winners,
    } = rules;
    for entry in entries
    {
        write_profile_mod_start(journal, entry)?;
        apply_profile_mod_for_run(
        entry,
        RunPaths { game_root, backup_root },
        journal,
        RunRules { skip_files, winners },
    )?;
    }
    return Ok(());
}

/// Apply the profile's line patches to the materialized files. Patches are
/// adapter-neutral: a target path plus ordered line operations. Encoding is
/// preserved (a UTF-16 config stays UTF-16), unmatched matches are journaled,
/// and the edit goes through the same backup/journal path as a copy so cleanup
/// restores the pre-run file.
fn apply_profile_patches_for_run(
    profile_extra: &BTreeMap<String, serde_json::Value>,
    game_root: &Path,
    backup_root: &Path,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let patches = parse_profile_patches(profile_extra)?;
    for (target, operations) in patches
    {
        let relative = path_from_package_root(&target)?;
        let dest = game_root.join(&relative);
        // A shared profile carries its patches; one aimed at the manager's own
        // records (the active profile, a mod's source or targets) is refused.
        if crate::reporting::is_in_state_directory(&dest, game_root)
        {
            writeln!(
                journal,
                "blocked_state={}|{}",
                escape_value(&target),
                escape_value(&dest.display().to_string())
            )?;
            log_warn!("patch target is the manager's own state, skipped: {target}");
            continue;
        }
        if !dest.is_file()
        {
            writeln!(journal, "patch_missing={}", escape_value(&target))?;
            log_warn!("patch target missing, skipped: {target}");
            continue;
        }
        let rendered = render_profile_patch(&dest, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            writeln!(
                journal,
                "patch_unmatched={}|{}",
                escape_value(&target),
                escape_value(unmatched)
            )?;
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        let mut context = CopyJournalContext {
            game_root,
            backup_root,
            journal,
        };
        apply_generated_bytes_with_journal(&content, &dest, &mut context)?;
        writeln!(
            journal,
            "patch_applied={}|{}",
            escape_value(&target),
            rendered.applied
        )?;
        log_info!("patched {target}: {} line edit(s)", rendered.applied);
    }
    return Ok(());
}

/// The install and backup roots one run copies between.
struct RunPaths<'a>
{
    game_root: &'a Path,
    backup_root: &'a Path,
}

/// The per-run skip and winner rules.
struct RunRules<'a>
{
    skip_files: &'a [String],
    winners: &'a WinnerRules<'a>,
}

pub(crate) fn render_profile_patch(
    dest: &Path,
    target: &str,
    operations: &[LinePatch],
) -> Result<RenderedProfilePatch, AppError>
{
    let bytes = fs::read(dest).with_context(|| format!("read patch target {}", dest.display()))?;
    let decoded = decode_text_with_encoding(&bytes);
    let outcome = apply_line_patches(&decoded.text, operations);
    let content = if outcome.text == decoded.text
    {
        None
    }
    else
    {
        Some(encode_text_strict(&outcome.text, decoded.encoding).map_err(|detail| {
            AppError::Usage(format!("cannot apply profile patch to {target}: {detail}"))
        })?)
    };
    return Ok(RenderedProfilePatch {
        content,
        applied: outcome.applied,
        unmatched: outcome.unmatched,
    });
}

/// For each enabled mod a `winners` rule names, the destinations its run would
/// write ([`winner_destination_key`]s). A winner claim decides only among a
/// destination's providers: `data/*.dat -> b` must not suppress another mod's
/// copy of a file `b` does not have, which no mod would then install. This
/// mirrors what a run copies: a disabled or needs-review mod provides nothing,
/// and bootstrap roots, runtime-layer and save files, and `skip_files` are
/// left out. A winner whose files cannot be listed without extracting an
/// archive (or whose config cannot be read) is [`WinnerFiles::Unlisted`], so
/// its claims apply as written. `entries` are the mods the run deploys; a
/// winner not among them is absent and provides nothing.
pub(crate) fn winner_provided_destinations(
    entries: &[ProfileModEntry],
    game_root: &Path,
    winners: &BTreeMap<String, String>,
    skip_files: &[String],
) -> WinnerProvides
{
    let named: BTreeSet<String> = winners.values().map(|id| id.to_lowercase()).collect();
    let mut provided = BTreeMap::new();
    for entry in entries
    {
        let id = entry.id.to_lowercase();
        if !named.contains(&id)
        {
            continue;
        }
        let Ok(config) = read_mod_config_json(&entry.config) else {
            provided.insert(id, WinnerFiles::Unlisted);
            continue;
        };
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !entry.enabled || !config.enabled || config.review.as_deref() == Some("needs-review")
        {
            provided.insert(id, WinnerFiles::Known(BTreeSet::new()));
            continue;
        }
        let source_root = match &config.source_root
        {
            Some(root) => root.clone(),
            None if config.package.is_dir() => config.package.clone(),
            None => {
                provided.insert(id, WinnerFiles::Unlisted);
                continue;
            }
        };
        let mut destinations = BTreeSet::new();
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if root.kind.eq_ignore_ascii_case("bootstrap")
            {
                continue;
            }
            let root_winner_destinations_value = root_winner_destinations(
                &root,
                WinnerRootScan {
                    source_root: &source_root,
                    game_root,
                    skip_files,
                },
            );
            destinations.extend(root_winner_destinations_value);
        }
        provided.insert(id, WinnerFiles::Known(destinations));
    }
    return provided;
}

/// The source and rules a winner-claim root scan reads.
struct WinnerRootScan<'a>
{
    source_root: &'a Path,
    game_root: &'a Path,
    skip_files: &'a [String],
}

/// The destination keys one install root contributes to a winner claim.
fn root_winner_destinations(
    root: &ModInstallRootJson,
    scan: WinnerRootScan<'_>,
) -> BTreeSet<String>
{
    let WinnerRootScan {
        source_root,
        game_root,
        skip_files,
    } = scan;
    let Ok(source_rel) = path_from_package_root(&root.source) else {
        return BTreeSet::new();
    };
    let Ok(target_rel) = path_from_package_root(&root.target) else {
        return BTreeSet::new();
    };
    let source = source_root.join(source_rel);
    let target_root = game_root.join(target_rel);
    let single_file = source.is_file();
    let files = if single_file
    {
        vec![source.clone()]
    }
    else
    {
        collect_files_recursive(&source).unwrap_or_default()
    };
    let mut destinations = BTreeSet::new();
    for file in files
    {
        if is_runtime_layer_file(&file) || is_save_file(&file, game_root)
        {
            continue;
        }
        let destination = install_root_destination(&file, &source, &target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        if should_skip_file(skip_files, destination.strip_prefix(game_root).unwrap_or(&destination))
        {
            continue;
        }
        let winner_destination_key_value = winner_destination_key(&destination, game_root);
        destinations.insert(winner_destination_key_value);
    }
    return destinations;
}

/// A profile's winner claims with the destinations each named winner provides.
struct WinnerRules<'a>
{
    claims: &'a BTreeMap<String, String>,
    provides: &'a WinnerProvides,
}

/// The profile's `winners` rules (target pattern → mod id), as a run reads
/// them.
pub(crate) fn profile_winners(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return extract_profile_winners(&profile.extra);
}

/// Profile `winners` map: destination pattern → mod id that should win.
fn extract_profile_winners(
    extra: &BTreeMap<String, serde_json::Value>,
) -> BTreeMap<String, String>
{
    return extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(pattern, winner)| {
                    winner
                        .as_str()
                        .map(|winner| (pattern.clone(), winner.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
}

/// The profile's `skip_files` patterns, as a run reads them: files no run
/// copies, whichever mod ships them.
pub(crate) fn profile_skip_files(profile: &ProfileJson) -> Vec<String>
{
    return extract_profile_list(&profile.extra, "skip_files");
}

/// Read a string array such as `skip_files` from the profile's unmodeled map.
fn extract_profile_list(
    extra: &BTreeMap<String, serde_json::Value>,
    key: &str,
) -> Vec<String>
{
    return extra
        .get(key)
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}

struct RunJournalHeader<'a>
{
    txid: &'a str,
    profile_name: &'a str,
    game_root: &'a Path,
}

fn write_profile_mod_start(
    journal: &mut fs::File,
    entry: &ProfileModEntry,
) -> Result<(), AppError>
{
    writeln!(
        journal,
        "profile_mod={}|{}|{}",
        escape_value(&entry.id),
        entry.load_order,
        escape_value(&entry.config.display().to_string())
    )?;
    return Ok(());
}

/// Whether a run deploys a profile-enabled mod with this config: one marked
/// `needs-review`, or disabled in its own mod.json, is skipped (see
/// [`apply_profile_mod_for_run`]). Preflight, the conflict index and the
/// dependency checks reason about the same set, so a mod the run skips never
/// satisfies another's requirement or wins a file it does not copy.
pub(crate) fn is_mod_config_deployable(config: &ModConfigJson) -> bool
{
    return config.enabled && config.review.as_deref() != Some("needs-review");
}

fn apply_profile_mod_for_run(
    entry: &ProfileModEntry,
    paths: RunPaths<'_>,
    journal: &mut fs::File,
    rules: RunRules<'_>,
) -> Result<(), AppError>
{
    let RunPaths {
        game_root,
        backup_root,
    } = paths;
    let RunRules {
        skip_files,
        winners,
    } = rules;
    let config = read_mod_config_json(&entry.config)?;
    if config.review.as_deref() == Some("needs-review")
    {
        writeln!(
            journal,
            "blocked_review={}|{}",
            escape_value(&config.id),
            escape_value(config.shape.as_deref().unwrap_or("unknown"))
        )?;
        log_warn!(
            "skipped {}: package shape {} requires review before it can run",
            config.id,
            config.shape.as_deref().unwrap_or("unknown")
        );
        return Ok(());
    }
    if !config.enabled
    {
        return Ok(());
    }
    let staging_root = staging_root_for_mod_config(&config, game_root)?;
    // Roots copy in the mod's configured order: the planner puts an overlay
    // after the tree it overlays, so a later root wins a shared file. This is
    // the same resolution preflight, the content index and VFS use.
    let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
    let mut run_context = RunInstallContext {
        game_root,
        backup_root,
        journal,
    };
    for root in roots
    {
        apply_run_install_root(
            &root,
            &staging_root,
            &mut run_context,
            RunRootScope {
                skip_files,
                winners,
                mod_id: &entry.id,
            },
        )?;
    }
    return Ok(());
}

fn staging_root_for_mod_config(
    config: &ModConfigJson,
    game_root: &Path,
) -> Result<PathBuf, AppError>
{
    return if let Some(source_root) = &config.source_root
    {
        Ok(source_root.clone())
    }
    else if config.package.is_dir()
    {
        Ok(config.package.clone())
    }
    else
    {
        extract_archive_to_named_staging(&config.package, game_root, &config.id)
    };
}

/// The per-run rules one install root is applied under.
struct RunRootScope<'a>
{
    skip_files: &'a [String],
    winners: &'a WinnerRules<'a>,
    mod_id: &'a str,
}

fn apply_run_install_root(
    root: &ModInstallRootJson,
    staging_root: &Path,
    context: &mut RunInstallContext,
    scope: RunRootScope<'_>,
) -> Result<(), AppError>
{
    let RunRootScope {
        skip_files,
        winners,
        mod_id,
    } = scope;
    if root.kind.eq_ignore_ascii_case("bootstrap")
    {
        write_blocked_bootstrap(context.journal, BlockedBootstrapEntry { source: &root.source, target: &root.target })?;
        return Ok(());
    }

    let source_abs = staging_root.join(path_from_package_root(&root.source)?);
    if !source_abs.exists()
    {
        write_missing_source(context.journal, &source_abs)?;
        return Ok(());
    }
    let target_root = context
        .game_root
        .join(path_from_package_root(&root.target)?);
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal: context.journal,
    };
    let policy = CopyPolicy {
        skip: skip_files,
        winners: if winners.claims.is_empty() {
            None
        } else {
            Some(winners.claims)
        },
        winner_provides: Some(winners.provides),
        mod_id,
    };
    return apply_copy_tree_with_journal_and_policy(
        &source_abs,
        &target_root,
        &mut copy_context,
        Some(&policy),
    );
}

fn write_blocked_bootstrap(journal: &mut fs::File, entry: BlockedBootstrapEntry<'_>) -> Result<(), AppError>
{
    let source = entry.source;
    let target = entry.target;
    writeln!(
        journal,
        "blocked_bootstrap={}|{}",
        escape_value(source),
        escape_value(target)
    )?;
    return Ok(());
}

struct BlockedBootstrapEntry<'a>
{
    source: &'a str,
    target: &'a str,
}

fn write_missing_source(journal: &mut fs::File, source_abs: &Path) -> Result<(), AppError>
{
    writeln!(
        journal,
        "missing_source={}",
        escape_value(&source_abs.display().to_string())
    )?;
    return Ok(());
}

/// Roll back a partially-materialized run and return the error to surface.
///
/// Returns the original `materialize_error` when rollback succeeds, or a
/// combined error when rollback itself fails. Returning [`AppError`] directly
/// (rather than `Result`) makes "this function always yields an error" a
/// type-level guarantee, so the caller needs no `unreachable!`.
fn rollback_failed_materialization(
    game_root: &Path,
    journal_path: &Path,
    mut journal: fs::File,
    materialize_error: AppError,
) -> AppError
{
    let flush_result = journal.flush();
    drop(journal);

    let rollback_result = match flush_result {
        Ok(()) => rollback_journal(journal_path, game_root),
        Err(err) => Err(AppError::Io(err)),
    };

    return match rollback_result
    {
        Ok(()) => materialize_error,
        Err(rollback_error) => AppError::Usage(format!(
            "failed to materialize profile: {materialize_error}; rollback also failed: {rollback_error}; journal: {}",
            journal_path.display()
        )),
    };
}

/// Express the profile's load order as a native ModLoader profile in
/// `modloader/modloader.ini`, so ModLoader's own per-folder priority — the thing
/// that actually decides which sandboxed mod wins a shared asset — matches the
/// order the user set. Written into a manager-owned `SAMM_<profile>` profile
/// (inheriting the user's `Default`) and activated per launch with `-modprof`, so
/// the user's own ModLoader config is never disturbed. A no-op when the profile
/// has no modloader-sandboxed mods or the file already reflects the same order.
struct ModLoaderPriorityRunContext<'a>
{
    entries: &'a [ProfileModEntry],
    profile_name: &'a str,
    game_root: &'a Path,
    backup_root: &'a Path,
    activate: bool,
}
fn write_modloader_priorities_for_run(
    context: ModLoaderPriorityRunContext<'_>,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let ini_path = context.game_root.join("modloader").join("modloader.ini");
    // The user's ini may be in their code page or UTF-16, with CRLF lines. It
    // is edited in place and written back the same way; one that cannot be
    // read is left alone, never replaced by a fresh file.
    let existing = if ini_path.exists()
    {
        match read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        {
            Ok(read) => Some(read),
            Err(err) =>
            {
                log_warn!(
                    "leaving {} unchanged: it could not be read ({err}); the run's ModLoader settings are not applied",
                    ini_path.display()
                );
                return Ok(());
            }
        }
    }
    else
    {
        None
    };
    let encoding = existing
        .as_ref()
        .map(|(_, encoding)| *encoding)
        .unwrap_or(TextEncoding::Utf8);
    let existing: Option<String> = existing.map(|(text, _)| text);
    let existing_ref = existing.as_deref().unwrap_or("");
    let crlf = existing_ref.contains("\r\n");
    let ini_limit = modloader_priority_limit(existing_ref);
    let mut folders = modloader_folder_priorities(context.entries, ini_limit)?;
    // Disabled modloader mods still sitting in `modloader/` (a persistent install)
    // are expressed as IgnoreMods so ModLoader skips them; never ignore a folder an
    // enabled mod is actively using.
    let mut ignore_folders =
        undeployed_modloader_folders(context.game_root, context.profile_name, &folders.priorities)?;
    let deployed_folders = deployed_modloader_folders(&context.game_root.join("modloader"));
    let overrides =
        read_modloader_overrides(&state_directory(context.game_root), context.profile_name);
    apply_folder_overrides(&mut folders, &overrides, &mut ignore_folders);
    let FolderPriorities { priorities: folder_priorities, limit } = folders;
    // ModLoader 0.3.9 dereferences an `IgnoreMods` entry that names no folder
    // and crashes during startup. An override can outlive the folder it was set
    // for (the mod was disabled before it was ever materialized), so drop those
    // entries at render time; they return automatically once the folder exists.
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    // Per-file exclusion globs the profile declares (a hand-added `ignore_files`
    // list), mapped to ModLoader's own `[IgnoreFiles]` so one file can be hidden
    // inside a mod without editing the mod.
    let ignore_files = profile_ignore_files(context.game_root, context.profile_name)?;
    // Nothing to express: no managed priority and nothing to ignore (ignore
    // lists only mean something where ModLoader is installed). A profile whose
    // ModLoader mods are all disabled still needs its IgnoreMods written.
    let ignore_files_apply =
        !ignore_files.is_empty() && context.game_root.join("modloader").is_dir();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if folder_priorities.is_empty()
        && ignore_folders.is_empty()
        && !ignore_files_apply
        && !context.activate
    {
        return Ok(());
    }
    let managed = modloader_managed_profile_name(context.profile_name);
    // Inherit the user's own active profile so their hand-set priorities and
    // ignore lists still apply; our section only layers the managed mods on top.
    // A managed profile never parents itself or another managed profile (a
    // previous `--activate` can leave `Profile = SAMM_<any>` active).
    let active = modloader_active_profile(existing_ref);
    let parent = super::content::modloader_managed_parent(&active);
    let rendered = render_modloader_managed_profile(ModLoaderManagedProfileRender {
        existing: existing.as_deref(),
        profile: &managed,
        parent: &parent,
        limit,
        folder_priorities: &folder_priorities,
        ignore_folders: &ignore_folders,
        ignore_files: &ignore_files,
    });
    let needs_activation = context.activate && !active.eq_ignore_ascii_case(&managed);
    if rendered.is_none() && !needs_activation
    {
        return Ok(());
    }
    let mut rendered = rendered.unwrap_or_else(|| existing_ref.to_string());
    if needs_activation
    {
        rendered = set_folder_config_profile(&rendered, &managed);
    }
    // The renderers work line by line in LF; restore the file's own endings,
    // then its encoding. A name the encoding cannot hold leaves the file alone
    // rather than silently corrupting it.
    if crlf
    {
        rendered = rendered.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let bytes = match encode_text_strict(&rendered, encoding)
    {
        Ok(bytes) => bytes,
        Err(err) =>
        {
            log_warn!(
                "leaving {} unchanged: the run's ModLoader settings cannot be written in its encoding ({err})",
                ini_path.display()
            );
            return Ok(());
        }
    };
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal,
    };
    return apply_generated_bytes_with_journal(&bytes, &ini_path, &mut copy_context);
}

pub(crate) fn render_profile_modloader_ini(
    existing: &str,
    profile_name: &str,
    render: ModloaderRender<'_>,
) -> Result<Option<String>, AppError>
{
    let ModloaderRender {
        entries,
        folder_overrides,
        ignore_files,
        modloader_root,
    } = render;
    let mut ordered: Vec<ProfileModEntry> = entries.to_vec();
    ordered.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let ini_limit = super::content::modloader_priority_limit(existing);
    let mut folders = modloader_folder_priorities(&ordered, ini_limit)?;
    let mut ignore_folders: Vec<String> = Vec::new();
    apply_folder_overrides(&mut folders, folder_overrides, &mut ignore_folders);
    let FolderPriorities { priorities: folder_priorities, limit } = folders;
    let deployed_folders = deployed_modloader_folders(modloader_root);
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    let managed = super::content::modloader_managed_profile_name(profile_name);
    let rendered = super::content::render_modloader_managed_profile(
        super::content::ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: &managed,
            parent: "Default",
            limit,
            folder_priorities: &folder_priorities,
            ignore_folders: &ignore_folders,
            ignore_files,
        },
    );
    return Ok(rendered.map(|text| {
        super::content::set_folder_config_profile(&text, &managed)
    }));
}

/// Assign each modloader-sandboxed mod a ModLoader priority from its rank in the
/// (already load-order-sorted) profile: later mods get higher priority so they
/// win, matching how later mods overwrite in the manager's own materialize order.
/// Mods with no `modloader/<folder>` target contribute nothing.
fn modloader_folder_priorities(
    entries: &[ProfileModEntry],
    ini_limit: i32,
) -> Result<FolderPriorities, AppError>
{
    let mut mods_folders: Vec<BTreeSet<String>> = Vec::new();
    for entry in entries
    {
        // The profile entry decides whether the mod runs; mod.json's own flag
        // can still be true for a mod the user disabled only in this profile.
        if !entry.enabled
        {
            continue;
        }
        let config = read_mod_config_json(&entry.config)?;
        // A mod the run skips (disabled in its mod.json, or held for review)
        // gets no priority: ranked, its folder loaded wherever it already sat.
        if !is_mod_config_deployable(&config)
        {
            continue;
        }
        let folders = modloader_folders_of(&config, &entry.root_overrides);
        if !folders.is_empty()
        {
            mods_folders.push(folders);
        }
    }

    let ordered_folders = solve_folder_order(&mods_folders)?;
    let count = ordered_folders.len();
    // ModLoader clamps every priority to its limit; more folders than the
    // limit allows need a higher one, or neighbours tie (the render raises it).
    let limit = ini_limit.max(i32::try_from(count).unwrap_or(i32::MAX));
    let mut folder_priorities = BTreeMap::new();
    for (rank, folder) in ordered_folders.iter().enumerate()
    {
        let spread_priority_value = spread_priority(rank, count, limit);
        folder_priorities.insert(folder.clone(), spread_priority_value);
    }
    return Ok(FolderPriorities {
        priorities: folder_priorities,
        limit,
    });
}

/// Layer a profile's ModLoader priority overrides on its load-order
/// priorities. A positive value pins that folder's priority, and raises the
/// limit when it is higher: clamped, a pin above the limit landed where the
/// load order's last folder already sat, the two tied, and ModLoader's
/// folder-name tie-break decided instead of the pin. Zero or less disables the
/// folder in ModLoader (`IgnoreMods`) though its files stay installed.
fn apply_folder_overrides(
    folders: &mut FolderPriorities,
    overrides: &BTreeMap<String, i32>,
    ignore_folders: &mut Vec<String>,
)
{
    for (folder, priority) in overrides
    {
        let present = folders
            .priorities
            .keys()
            .find(|existing| existing.eq_ignore_ascii_case(folder))
            .cloned();
        if *priority > 0
        {
            // A pin for a folder the profile does not run changes nothing.
            let Some(key) = present else {
                continue;
            };
            folders.limit = folders.limit.max(*priority);
            folders.priorities.insert(key, *priority);
            continue;
        }
        let ignored = match present
        {
            Some(key) =>
            {
                folders.priorities.remove(&key);
                key
            }
            None => folder.clone(),
        };
        let listed = ignore_folders.iter().any(|existing| existing.eq_ignore_ascii_case(&ignored));
        if !listed
        {
            ignore_folders.push(ignored);
        }
    }
}

/// The ModLoader priority of each of a profile's folders, and the
/// `PriorityLimit` that keeps them distinct: the ini's own, or the folder
/// count when there are more folders than it allows.
struct FolderPriorities
{
    priorities: BTreeMap<String, i32>,
    limit: i32,
}

/// Render a profile's native ModLoader section into an existing `modloader.ini`
/// and activate it. Used by deployment engines that run from their own tree
/// (copy-on-write) instead of materializing into the base install.
/// The profile data a ModLoader ini render reads.
pub(crate) struct ModloaderRender<'a>
{
    pub(crate) entries: &'a [ProfileModEntry],
    pub(crate) folder_overrides: &'a BTreeMap<String, i32>,
    pub(crate) ignore_files: &'a [String],
    pub(crate) modloader_root: &'a Path,
}

/// Folder names physically present under a `modloader/` directory. ModLoader
/// 0.3.9 crashes when `IgnoreMods` names a folder that is not there, so only
/// folders present at render time may be ignored; an override for a folder that
/// is added later takes effect on the next render.
fn deployed_modloader_folders(modloader_root: &Path) -> BTreeSet<String>
{
    let mut folders = BTreeSet::new();
    let Ok(entries) = fs::read_dir(modloader_root)
    else
    {
        return folders;
    };
    for entry in entries.flatten()
    {
        if entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false)
            && let Some(name) = entry.file_name().to_str()
        {
            folders.insert(name.to_string());
        }
    }
    return folders;
}

/// A named ordering rule between ModLoader folders. `above` must load after
/// `below` (higher priority number) for the rule to hold.
struct PriorityConstraint
{
    id: String,
    above_contains: String,
    below_contains: String,
}

/// Resolve the profile's load order into a folder order that satisfies the
/// priority constraints from the compatibility catalog, using a stable
/// topological sort so unrelated folders keep their relative order.
fn solve_folder_order(mods_folders: &[BTreeSet<String>]) -> Result<Vec<String>, AppError>
{
    let constraints: Vec<PriorityConstraint> = crate::workspace::priority_constraints()
        .into_iter()
        .map(|constraint| PriorityConstraint {
            id: constraint.id,
            above_contains: constraint.above,
            below_contains: constraint.below,
        })
        .collect();
    return solve_folder_order_with(mods_folders, &constraints);
}

/// The folder-index edges one priority constraint requires.
fn constraint_edges(
    constraint: &PriorityConstraint,
    original: &[String],
) -> Vec<(usize, usize)>
{
    let above_needle = constraint.above_contains.to_ascii_lowercase();
    let below_needle = constraint.below_contains.to_ascii_lowercase();
    let above: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&above_needle))
        .map(|(idx, _)| idx)
        .collect();
    let below: Vec<usize> = original
        .iter()
        .enumerate()
        .filter(|(_, folder)| folder.to_ascii_lowercase().contains(&below_needle))
        .map(|(idx, _)| idx)
        .collect();
    let mut edges = Vec::new();
    for &above_idx in &above
    {
        for &below_idx in &below
        {
            if above_idx != below_idx
            {
                edges.push((below_idx, above_idx));
            }
        }
    }
    return edges;
}

fn solve_folder_order_with(
    mods_folders: &[BTreeSet<String>],
    constraints: &[PriorityConstraint],
) -> Result<Vec<String>, AppError>
{
    let mut original: Vec<String> = Vec::new();
    for folders in mods_folders
    {
        for folder in folders
        {
            if !original.iter().any(|existing| existing.eq_ignore_ascii_case(folder))
            {
                original.push(folder.clone());
            }
        }
    }
    if original.is_empty()
    {
        return Ok(original);
    }

    // Edges point from the folder that must load first to the one that must load
    // after it.
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for constraint in constraints
    {
        let constraint_edges_value = constraint_edges(constraint, &original);
        edges.extend(constraint_edges_value);
    }
    if edges.is_empty()
    {
        return Ok(original);
    }

    let count = original.len();
    let mut indegree = vec![0usize; count];
    for &(_, to) in &edges
    {
        indegree[to] += 1;
    }
    let mut emitted = vec![false; count];
    let mut order: Vec<String> = Vec::new();
    while order.len() < count
    {
        // Ready nodes keep their original position as the tiebreak, so a profile
        // without constraints is unchanged.
        let Some(next) = (0..count).find(|&idx| !emitted[idx] && indegree[idx] == 0) else {
            return Err(AppError::Usage(format!(
                "priority constraints are unsatisfiable (cycle) at {}; fix the profile load order",
                constraints
                    .first()
                    .map(|constraint| constraint.id.as_str())
                    .unwrap_or("priority constraints")
            )));
        };
        emitted[next] = true;
        order.push(original[next].clone());
        for &(from, to) in &edges
        {
            if from == next && !emitted[to]
            {
                indegree[to] = indegree[to].saturating_sub(1);
            }
        }
    }
    return Ok(order);
}

/// Folders of modloader mods the run does **not** deploy (disabled in the
/// profile or in their own mod.json, or held for review), so ModLoader can be
/// told to ignore them even when they persist on disk. Excludes any folder a
/// deployed mod uses, so a shared folder is never ignored out from under an
/// active mod. Reads the full (unfiltered) profile; an entry whose config is
/// missing or unreadable is skipped rather than failing the run.
fn undeployed_modloader_folders(
    game_root: &Path,
    profile_name: &str,
    enabled_priorities: &BTreeMap<String, i32>,
) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    let enabled: BTreeSet<String> = enabled_priorities.keys().cloned().collect();
    let mut ignore: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        // Every mod the run does not deploy: disabled in the profile or in its
        // own mod.json, or held for review. Only profile-disabled mods were
        // ignored, so a held mod's folder already in place still loaded.
        if entry.enabled && is_mod_config_deployable(&config)
        {
            continue;
        }
        for folder in modloader_folders_of(&config, &entry.root_overrides)
        {
            if !enabled.contains(&folder)
            {
                ignore.insert(folder);
            }
        }
    }
    return Ok(ignore.into_iter().collect());
}

/// The `modloader/<folder>` sandbox folders a mod config installs into, after the
/// profile's per-root overrides are applied.
pub(crate) fn modloader_folders_of(
    config: &ModConfigJson,
    overrides: &BTreeMap<String, ProfileRootOverride>,
) -> BTreeSet<String>
{
    let roots = effective_install_roots(&config.install_roots, overrides);
    return roots
        .iter()
        .filter_map(|root| modloader_folder_from_target(&root.target))
        .collect();
}

/// Per-file exclusion globs declared by the profile's hand-added `ignore_files`
/// array (preserved verbatim in the profile's `extra` map). Each becomes a
/// `[Profiles.<name>.IgnoreFiles]` entry; ModLoader matches them against a file's
/// basename and its mod-relative path (`*`/`?` globs, case-insensitive). Absent or
/// malformed → no exclusions.
fn profile_ignore_files(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    return Ok(extract_ignore_files(&profile.extra));
}

/// Pull a `["*.dff", …]` string array out of the profile's unmodeled `extra`,
/// trimming blanks. Anything that is not an array of string_list is ignored.
fn extract_ignore_files(extra: &BTreeMap<String, serde_json::Value>) -> Vec<String>
{
    return extra
        .get("ignore_files")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}

/// Append `-modprof <managed>` for a launch after a run, so ModLoader applies
/// the profile's managed section (priorities, IgnoreMods, IgnoreFiles) the run
/// wrote, unless the user's own arguments already choose a ModLoader mode
/// (`-nomods`, `-mod`, `-modprof` are mutually exclusive) or no managed section
/// was written. Every launch that follows a copy run goes through this.
pub(crate) fn add_modloader_profile_argument(
    game_root: &Path,
    profile_name: &str,
    launch_args: &mut Vec<String>,
)
{
    if should_launch_args_select_modloader_mode(launch_args)
    {
        return;
    }
    if let Some(managed) = modloader_run_profile(game_root, profile_name)
    {
        launch_args.push("-modprof".to_string());
        launch_args.push(managed);
    }
}

/// The `-modprof` profile name to activate for this run, or `None` when no
/// managed profile is present to activate. Decided by the just-written
/// `modloader.ini` itself — the presence of our `[Profiles.<name>.Priority]`
/// section is exactly the condition for activating it — so the launch argument
/// can never disagree with what was written, and an unreadable/absent ini simply
/// means "don't pass -modprof" (a no-op for the game either way).
/// Whether the user's launch args already pick a ModLoader mode (`-nomods`,
/// `-mod`, or `-modprof`). ModLoader treats these as mutually exclusive, so the
/// manager must not append its own `-modprof` on top — it would be ignored, and
/// silently overriding an explicit `-nomods` would be worse. Matched
/// case-insensitively, like ModLoader's own `_wcsicmp` parsing.
fn should_launch_args_select_modloader_mode(args: &[String]) -> bool
{
    return args.iter().any(|arg| {
        let arg = arg.trim();
        arg.eq_ignore_ascii_case("-nomods")
            || arg.eq_ignore_ascii_case("-mod")
            || arg.eq_ignore_ascii_case("-modprof")
    });
}

fn modloader_run_profile(game_root: &Path, profile_name: &str) -> Option<String>
{
    let managed = modloader_managed_profile_name(profile_name);
    // Any managed content section counts: a profile whose ModLoader mods are
    // all disabled has an IgnoreMods section and no Priority section. The run
    // wrote it in the ini's own code page, so it is read back in that page.
    let has_section = crate::planning::read_modloader_ini(game_root)
        .map(|text| {
            ["Priority", "IgnoreMods", "IgnoreFiles"].iter().any(|section| {
                let header = format!("[Profiles.{managed}.{section}]");
                text.lines().any(|line| line.trim().eq_ignore_ascii_case(&header))
            })
        })
        .unwrap_or(false);
    return has_section.then_some(managed);
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
/// A non-string ignore-list entry the fixture ignores.
const SAMPLE_IGNORED_NUMBER: u32 = 42;
    use super::{extract_ignore_files, should_launch_args_select_modloader_mode, materialize_profile_for_run, modloader_run_profile, prepare_run, PrepareRunOptions};
    use crate::prelude::*;

    #[cfg(windows)]
    #[test]
    fn a_failed_cleanup_is_reported_even_when_the_game_exits_with_an_error()
    {
        // The "game" (cmd.exe as the profile's launcher) deletes the run's
        // backups, so the rollback cannot put the original back, then exits
        // with 3. The user must hear that the folder is still modded, and
        // where the journal is, not only that the game failed.
        let game_root = test_root("launch_cleanup_failure");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).expect("create fixture");
        fs::write(source.join("payload").join("m.txt"), "m").expect("write fixture");
        ensure_state(&game_root).expect("create state");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let mod_folder = game_root.join("modloader").join("m");
        fs::create_dir_all(&mod_folder).expect("create the mod folder");
        fs::write(mod_folder.join("m.txt"), "original").expect("a file the run backs up");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
            .expect("set launcher");
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec!["/C".to_string(), r"rmdir /s /q .sa-mod-manager\backups&exit 3".to_string()],
        )
        .expect("set launch args");

        let error = prepare_run(
            &game_root,
            "default",
            PrepareRunOptions {
                launch: true,
                ..Default::default()
            },
        )
        .expect_err("the game failed and the cleanup failed")
        .to_string();

        assert!(error.contains("cleanup"), "the failed cleanup is reported: {error}");
        assert!(error.contains(".journal"), "the journal to retry is named: {error}");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn prepare_run_rejects_an_unknown_variant_before_materializing()
    {
        let game_root = test_root("prepare_unknown_variant");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("m.txt"), "m").expect("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        set_profile_variant(&game_root, "default", Some("bogus".to_string()))
            .expect("the test fixture is created before this assertion reads it");

        let err = prepare_run(
            &game_root,
            "default",
            PrepareRunOptions {
                launch: true,
                ..Default::default()
            },
        )
        .unwrap_err()
        .to_string();

        assert!(err.contains("bogus"));
        // Nothing was copied: the variant is rejected before materialization.
        assert!(!game_root.join("modloader").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn prepare_run_reports_the_journal_for_a_materializing_run()
    {
        let game_root = test_root("prepare_report");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("m.txt"), "m").expect("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        let report = prepare_run(&game_root, "default", PrepareRunOptions::default())
            .expect("a materializing prepare run succeeds");

        assert_eq!(report.profile, "default");
        assert!(!report.launched);
        assert!(report.overrides.is_empty());
        assert!(report.launch_args.is_empty());
        assert!(
            Path::new(&report.journal).is_file(),
            "the report names the journal it left in place: {}",
            report.journal
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }


    #[test]
    fn user_modloader_flags_suppress_our_modprof()
    {
        // A user who set any ModLoader mode keeps it; we don't append a dead -modprof.
        for arg in user_modloader_flags_suppress_our_modprof_cases()
        {
            assert!(
                should_launch_args_select_modloader_mode(&[arg.to_string()]),
                "{arg}"
            );
        }
        // Unrelated args leave us free to add -modprof.
        assert!(!should_launch_args_select_modloader_mode(&[
            "-nointro".to_string(),
            "-windowed".to_string()
        ]));
        assert!(!should_launch_args_select_modloader_mode(&[]));
    }


    /// Cases for `user_modloader_flags_suppress_our_modprof`, declared apart from the logic that reads them.
    fn user_modloader_flags_suppress_our_modprof_cases() -> Vec<&'static str>
    {
        return vec!["-nomods", "-NoMods", "-mod", "-modprof"];
    }
    #[test]
    fn ignore_files_are_pulled_from_profile_extra()
    {
        let mut extra = BTreeMap::new();
        extra.insert(
            "ignore_files".to_string(),
            serde_json::json!(["*.dff", "  to_ignore/x.txd  ", "", SAMPLE_IGNORED_NUMBER]),
        );
        let files = extract_ignore_files(&extra);
        // Strings are trimmed and kept; blanks and non-string_list dropped.
        assert_eq!(
            files,
            vec!["*.dff".to_string(), "to_ignore/x.txd".to_string()]
        );
        // No key -> empty.
        assert!(extract_ignore_files(&BTreeMap::new()).is_empty());
    }

    #[test]
    fn materialize_profile_rolls_back_files_when_later_mod_fails()
    {
        let game_root = test_root("materialize_rollback");
        let first_source = game_root.join("sources").join("first");
        let second_source = game_root.join("sources").join("second");
        let first_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("first")
            .join("mod.json");
        let second_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("second")
            .join("mod.json");

        fs::create_dir_all(first_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(second_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(first_source.join("payload").join("first.txt"), "first").expect("the test fixture is created before this assertion reads it");
        fs::write(second_source.join("payload").join("second.txt"), "second").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &first_config,
            "first",
            &first_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/first",
            },
        );
        write_test_mod_config(
            &second_config,
            "second",
            &second_source,
            TestModConfigRoot {
                source: "payload",
                target: "../bad",
            },
        );
        write_test_profile(&game_root, &first_config, &second_config);

        let result = materialize_profile_for_run(&game_root, "default");

        assert!(result.is_err());
        assert!(
            !game_root
                .join("modloader")
                .join("first")
                .join("first.txt")
                .exists()
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_that_dies_after_copying_is_still_recorded_as_applied()
    {
        // The deploy history recorded a run only once its materialization
        // returned. A run that died part way (the process killed, the machine
        // down) had copied and journaled mod files, but nothing said it was in
        // the game folder: gc could prune its journal and the backups of the
        // originals, and installs, adopt and baselines went on over its files.
        let game_root = test_root("run_dies_after_copy");
        let first_source = game_root.join("sources").join("first");
        let second_source = game_root.join("sources").join("second");
        let config = |id: &str| {
            return game_root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        };
        fs::create_dir_all(first_source.join("payload")).expect("the first mod's files");
        fs::create_dir_all(second_source.join("payload")).expect("the second mod's files");
        fs::write(first_source.join("payload").join("first.txt"), "first").expect("the first mod's file");
        fs::write(second_source.join("payload").join("second.txt"), "second").expect("the second mod's file");
        ensure_state(&game_root).expect("the state folder");
        write_test_mod_config(
            &config("first"),
            "first",
            &first_source,
            TestModConfigRoot { source: "payload", target: "modloader/first" },
        );
        write_test_mod_config(
            &config("second"),
            "second",
            &second_source,
            TestModConfigRoot { source: "payload", target: "modloader/second" },
        );
        write_test_profile(&game_root, &config("first"), &config("second"));

        super::CRASH_AFTER_COPY.with(|flag| flag.set(true));
        let died = std::panic::catch_unwind(|| materialize_profile_for_run(&game_root, "default"));
        super::CRASH_AFTER_COPY.with(|flag| flag.set(false));

        assert!(died.is_err(), "the run died part way");
        assert!(
            game_root.join("modloader").join("first").join("first.txt").is_file(),
            "its copies are in the game folder"
        );
        assert_eq!(
            crate::planning::deploy_history::applied_runs(&game_root).len(),
            1,
            "the run in the game folder is recorded as applied"
        );
        remove_directory_if_exists(&game_root).expect("remove the fixture");
    }

    #[test]
    fn materialize_profile_applies_enabled_mods_in_load_order()
    {
        let game_root = test_root("materialize_load_order");
        let early_source = game_root.join("sources").join("early");
        let late_source = game_root.join("sources").join("late");
        let disabled_source = game_root.join("sources").join("disabled");
        let early_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("early")
            .join("mod.json");
        let late_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("late")
            .join("mod.json");
        let disabled_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("disabled")
            .join("mod.json");

        fs::create_dir_all(early_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(late_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(disabled_source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(early_source.join("payload").join("shared.txt"), "early").expect("the test fixture is created before this assertion reads it");
        fs::write(late_source.join("payload").join("shared.txt"), "late").expect("the test fixture is created before this assertion reads it");
        fs::write(
            disabled_source.join("payload").join("disabled.txt"),
            "disabled",
        )
        .expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &early_config,
            "early",
            &early_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/order",
            },
        );
        write_test_mod_config(
            &late_config,
            "late",
            &late_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/order",
            },
        );
        write_test_mod_config(
            &disabled_config,
            "disabled",
            &disabled_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/order",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("late", TestModState::Enabled, SECOND_LOAD_ORDER, &late_config),
                test_profile_entry("disabled", TestModState::Disabled, THIRD_LOAD_ORDER, &disabled_config),
                test_profile_entry("early", TestModState::Enabled, FIRST_LOAD_ORDER, &early_config),
            ],
        );

        let journal = materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        assert_eq!(
            fs::read_to_string(game_root.join("modloader").join("order").join("shared.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "late"
        );
        assert!(
            !game_root
                .join("modloader")
                .join("order")
                .join("disabled.txt")
                .exists()
        );
        let journal_text = fs::read_to_string(journal).expect("the test fixture is created before this assertion reads it");
        let early_idx = journal_text.find("profile_mod=early|100").expect("the test fixture is created before this assertion reads it");
        let late_idx = journal_text.find("profile_mod=late|200").expect("the test fixture is created before this assertion reads it");
        assert!(early_idx < late_idx);
        assert!(!journal_text.contains("profile_mod=disabled"));
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn profile_root_override_disables_a_specific_install_root()
    {
        let game_root = test_root("root_override");
        let source = game_root.join("sources").join("mod");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("mod")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "mod",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/target",
            },
        );

        let mut overrides = BTreeMap::new();
        overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: Some(false),
                target: None,
            },
        );
        let entry = ProfileModEntry {
            id: "mod".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config: config.clone(),
            root_overrides: overrides,
        };
        write_profile_entries(&game_root, &[entry]);

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        assert!(
            !game_root
                .join("modloader")
                .join("target")
                .join("file.txt")
                .exists(),
            "root disabled by profile override should not materialize"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn profile_root_override_retargets_a_specific_install_root()
    {
        let game_root = test_root("root_retarget");
        let source = game_root.join("sources").join("mod");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("mod")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "mod",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/target",
            },
        );

        let mut overrides = BTreeMap::new();
        overrides.insert(
            "payload".to_string(),
            ProfileRootOverride {
                enabled: None,
                target: Some("modloader/retargeted".to_string()),
            },
        );
        let entry = ProfileModEntry {
            id: "mod".to_string(),
            enabled: true,
            load_order: FIRST_LOAD_ORDER,
            config: config.clone(),
            root_overrides: overrides,
        };
        write_profile_entries(&game_root, &[entry]);

        materialize_profile_for_run(&game_root, "default").expect("the test fixture is created before this assertion reads it");

        // Files land at the profile's overridden target, not the mod's default.
        assert!(
            game_root
                .join("modloader")
                .join("retargeted")
                .join("file.txt")
                .exists(),
            "root should materialize at the profile-overridden target"
        );
        assert!(
            !game_root
                .join("modloader")
                .join("target")
                .join("file.txt")
                .exists(),
            "root should not materialize at the mod's default target"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn materialize_profile_rejects_duplicate_enabled_mod_ids()
    {
        let game_root = test_root("materialize_duplicate_profile_id");
        let source = game_root.join("sources").join("dup");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("dup")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("file.txt"), "payload").expect("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "dup",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/dup",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("dup", TestModState::Enabled, FIRST_LOAD_ORDER, &config),
                test_profile_entry("dup", TestModState::Enabled, SECOND_LOAD_ORDER, &config),
            ],
        );

        let err = materialize_profile_for_run(&game_root, "default")
            .unwrap_err()
            .to_string();

        assert!(err.contains("duplicate enabled mod id"));
        assert!(!game_root.join("modloader").join("dup").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn materialize_profile_rejects_missing_enabled_mod_config_before_copying()
    {
        let game_root = test_root("materialize_missing_config");
        let missing_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("missing")
            .join("mod.json");
        ensure_state(&game_root).expect("the test fixture is created before this assertion reads it");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("missing", TestModState::Enabled, FIRST_LOAD_ORDER, &missing_config)],
        );

        let err = materialize_profile_for_run(&game_root, "default")
            .unwrap_err()
            .to_string();

        // Preflight now blocks an enabled mod with an unreadable config before
        // materialization starts, instead of aborting mid-copy.
        assert!(err.contains("no readable mod.json"));
        assert!(!game_root.join("modloader").join("missing").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
/// Fixture values: the ModLoader ordering under judgment is what these name.
const FIRST_LOAD_ORDER: i32 = 100;
const SECOND_LOAD_ORDER: i32 = 200;
const THIRD_LOAD_ORDER: i32 = 300;
const SAMPLE_ORDER_LEN: usize = 3;
/// A CRLF check compares adjacent bytes.
const PAIR_WINDOW: usize = 2;

    #[test]
    fn priority_solver_puts_proper_fixes_after_rosa()
    {
        let mods = vec![
            BTreeSet::from(["Proper Fixes".to_string()]),
            BTreeSet::from(["Unrelated".to_string()]),
            BTreeSet::from(["RoSA Project Evolved".to_string()]),
        ];
        let constraints = [super::PriorityConstraint {
            id: "test-priority".to_string(),
            above_contains: "proper fixes".to_string(),
            below_contains: "rosa".to_string(),
        }];
        let order = super::solve_folder_order_with(&mods, &constraints)
            .fixture("constraints are satisfiable");
        let position = |needle: &str| {
            order
                .iter()
                .map(String::as_str)
                .position(|folder| folder.eq_ignore_ascii_case(needle))
                .fixture("folder is present")
        };
        assert!(position("Proper Fixes") > position("RoSA Project Evolved"));
        assert_eq!(order.len(), SAMPLE_ORDER_LEN);
    }

    #[test]
    fn priority_solver_without_constraints_preserves_load_order()
    {
        let mods = vec![
            BTreeSet::from(["First".to_string()]),
            BTreeSet::from(["Second".to_string()]),
        ];
        assert_eq!(
            super::solve_folder_order_with(&mods, &[]).fixture("no constraints"),
            vec!["First".to_string(), "Second".to_string()]
        );
    }

    #[test]
    fn materialize_writes_modloader_priorities_from_load_order()
    {
        let game_root = test_root("materialize_ml_priorities");
        let early_source = game_root.join("sources").join("early");
        let late_source = game_root.join("sources").join("late");
        let early_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("early")
            .join("mod.json");
        let late_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("late")
            .join("mod.json");
        fs::create_dir_all(early_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(late_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(early_source.join("payload").join("left.dff"), "e").fixture("the test fixture is created before this assertion reads it");
        fs::write(late_source.join("payload").join("right.dff"), "l").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
        // Each mod is sandboxed in its own modloader/<folder>; on disk they never
        // collide, so only the written priority can order them.
        write_test_mod_config(
            &early_config,
            "early",
            &early_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/early_mod",
            },
        );
        write_test_mod_config(
            &late_config,
            "late",
            &late_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/late_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("late", TestModState::Enabled, SECOND_LOAD_ORDER, &late_config),
                test_profile_entry("early", TestModState::Enabled, FIRST_LOAD_ORDER, &early_config),
            ],
        );

        let journal = materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
        // Later load order -> higher ModLoader priority (wins at runtime, where
        // the run's -modprof profile applies, not the untouched active one).
        let priorities = crate::planning::read_modloader_priorities_for_profile(&game_root, "default").fixture("the test fixture is created before this assertion reads it");
        assert!(
            priorities.for_folder("late_mod") > priorities.for_folder("early_mod"),
            "later mod must get higher ModLoader priority; ini was:\n{ini}"
        );
        // Written into a manager-owned native profile that inherits Default.
        assert!(
            ini.contains("[Profiles.SAMM_default.Priority]"),
            "ini was:\n{ini}"
        );
        assert!(
            ini.contains("[Profiles.SAMM_default.Config]"),
            "ini was:\n{ini}"
        );
        assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
        // That profile is what the run activates via -modprof.
        assert_eq!(
            modloader_run_profile(&game_root, "default").as_deref(),
            Some("SAMM_default")
        );
        // The ini write is journaled, so an ephemeral run's rollback restores it.
        let journal_text = fs::read_to_string(&journal).fixture("the test fixture is created before this assertion reads it");
        assert!(
            journal_text.contains("modloader.ini"),
            "ini write should be journaled for rollback"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn activate_sets_folder_config_profile_without_self_parent()
    {
        let game_root = test_root("materialize_activate");
        let source = game_root.join("sources").join("one");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("one")
            .join("mod.json");
        fs::create_dir_all(source.join("payload"))
            .fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("one.dff"), "1")
            .fixture("the test fixture is created before this assertion reads it");
        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &config,
            "one",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/one_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("one", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run_preflighted_with_force(
            &game_root,
            "default",
            Activation::Activate,
            ForceMode::Unforced,
        )
        .fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the test fixture is created before this assertion reads it");
        assert!(ini.contains("[Folder.Config]"), "ini was:\n{ini}");
        assert!(ini.contains("Profile = SAMM_default"), "ini was:\n{ini}");
        assert!(ini.contains("Parents = Default"), "ini was:\n{ini}");
        assert!(!ini.contains("Parents = SAMM_default"), "self-parent must be avoided");
        remove_directory_if_exists(&game_root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn disabled_modloader_mod_is_written_as_ignoremods()
    {
        let game_root = test_root("materialize_ignoremods");
        let on_source = game_root.join("sources").join("on");
        let off_source = game_root.join("sources").join("off");
        let on_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("on")
            .join("mod.json");
        let off_config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("off")
            .join("mod.json");
        fs::create_dir_all(on_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(off_source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(on_source.join("payload").join("left.dff"), "on").fixture("the test fixture is created before this assertion reads it");
        fs::write(off_source.join("payload").join("right.dff"), "off").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
        write_test_mod_config(
            &on_config,
            "on",
            &on_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/on_mod",
            },
        );
        write_test_mod_config(
            &off_config,
            "off",
            &off_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/off_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[
                test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &on_config),
                // Disabled: its folder should be ignored, not materialized.
                test_profile_entry("off", TestModState::Disabled, SECOND_LOAD_ORDER, &off_config),
            ],
        );
        // A persistent install can leave a disabled mod's folder behind; that is
        // the case IgnoreMods exists for. A folder that was never materialized is
        // covered by `ignoremods_omits_folders_that_are_not_deployed`.
        fs::create_dir_all(game_root.join("modloader").join("off_mod"))
            .fixture("the test fixture is created before this assertion reads it");

        materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini")).fixture("the test fixture is created before this assertion reads it");
        assert!(
            ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
            "ini was:\n{ini}"
        );
        assert!(
            ini.contains("off_mod"),
            "disabled folder should be ignored; ini was:\n{ini}"
        );
        assert!(
            !ini.lines().any(|line| line.trim_start().starts_with("off_mod =")),
            "a disabled profile entry must not contribute a priority; ini was:\n{ini}"
        );
        // The disabled folder was pre-existing (a persistent install); the run
        // ignores it rather than treating it as materialized output.
        assert!(game_root.join("modloader").join("off_mod").exists());
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_legacy_encoded_modloader_ini_keeps_the_users_settings()
    {
        // modloader.ini was read as UTF-8 only. One saved in the system code
        // page (a folder name with an accent) failed to read, was treated as
        // absent, and the run wrote a fresh file over it: the user's own
        // profile and IgnoreMods were gone for the session.
        let game_root = test_root("modloader_ini_cp1252");
        let source = game_root.join("sources").join("on");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("left.dff"), "on").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("on").join("mod.json");
        write_test_mod_config(
            &config,
            "on",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/on_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("on", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("Carros \u{c7}")).fixture("create fixture");
        let ini_path = game_root.join("modloader").join("modloader.ini");
        fs::write(
            &ini_path,
            b"[Folder.Config]\r\nProfile = Mine\r\n\r\n[Profiles.Mine.IgnoreMods]\r\nCarros \xC7\r\n",
        )
        .fixture("write a cp1252 ini");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let bytes = fs::read(&ini_path).fixture("read ini");
        let contains = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
        assert!(contains(b"Profile = Mine\r\n"), "keeps its CRLF lines: {}", String::from_utf8_lossy(&bytes));
        assert!(!bytes.windows(PAIR_WINDOW).any(|pair| pair[1] == b'\n' && pair[0] != b'\r'), "no bare LF");
        assert!(contains(b"[Profiles.Mine.IgnoreMods]"), "{}", String::from_utf8_lossy(&bytes));
        assert!(contains(b"Carros \xC7"), "the name keeps its code page bytes");
        assert!(contains(b"[Profiles.SAMM_default.Priority]"), "{}", String::from_utf8_lossy(&bytes));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_disabled_modloader_folder_is_ignored_when_no_modloader_mod_is_enabled()
    {
        // The managed section was written only when some enabled mod had a
        // ModLoader priority, and the launch activated it only when it held a
        // Priority section. With the profile's only ModLoader mod disabled
        // (its folder still in modloader/, as an adopted mod's is), nothing
        // was written and ModLoader loaded the disabled folder.
        let game_root = test_root("ignoremods_without_priorities");
        let off_source = game_root.join("sources").join("off");
        fs::create_dir_all(off_source.join("payload")).fixture("create fixture");
        fs::write(off_source.join("payload").join("right.dff"), "off").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let off_config = game_root.join(".sa-mod-manager").join("mods").join("off").join("mod.json");
        write_test_mod_config(
            &off_config,
            "off",
            &off_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/off_mod",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("off", TestModState::Disabled, FIRST_LOAD_ORDER, &off_config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("off_mod")).fixture("create fixture");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
        assert!(ini.contains("off_mod"), "ini was:\n{ini}");
        assert_eq!(
            modloader_run_profile(&game_root, "default").as_deref(),
            Some("SAMM_default"),
            "the launch activates the section that ignores it"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn ignoremods_omits_folders_that_are_not_deployed()
    {
        let game_root = test_root("ignore_missing_folder");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader)
            .fixture("the test fixture is created before this assertion reads it");
        let overrides = BTreeMap::from([("Ghost Mod".to_string(), 0)]);
        let rendered = super::render_profile_modloader_ini(
        "",
        "default",
        super::ModloaderRender {
            entries: &[],
            folder_overrides: &overrides,
            ignore_files: &[],
            modloader_root: &modloader,
        },
    )
        .fixture("render profile")
        .fixture("the profile is rendered");
        // ModLoader 0.3.9 crashes when IgnoreMods names a folder that does not
        // exist, so an override for a never-materialized folder must be dropped.
        assert!(!rendered.contains("Ghost Mod"), "ini was:\n{rendered}");
        assert!(!rendered.contains("IgnoreMods"), "ini was:\n{rendered}");
        remove_directory_if_exists(&game_root)
            .fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn no_modloader_mods_writes_no_profile_and_no_modprof()
    {
        let game_root = test_root("materialize_no_ml");
        let source = game_root.join("sources").join("cleo_only");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("cleo_only")
            .join("mod.json");
        fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("script.cs"), "x").fixture("the test fixture is created before this assertion reads it");

        ensure_state(&game_root).fixture("the test fixture is created before this assertion reads it");
        // A CLEO-only mod targets CLEO/, never a modloader sandbox.
        write_test_mod_config(
            &config,
            "cleo_only",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "CLEO",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("cleo_only", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run(&game_root, "default").fixture("the test fixture is created before this assertion reads it");

        // No modloader mods -> no managed profile written, so nothing to activate.
        assert!(!game_root.join("modloader").join("modloader.ini").exists());
        assert_eq!(modloader_run_profile(&game_root, "default"), None);
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_does_not_inherit_a_managed_profile_left_active()
    {
        // `prepare-run pa --activate` then `cleanup-run --keep-ini` leaves
        // `SAMM_pa` active. The next run's managed profile took the active
        // profile as its parent, and ModLoader adds a parent's IgnoreMods to
        // its child's: a mod pa disabled was ignored in every later run.
        let game_root = test_root("managed_parent_left_active");
        let source = game_root.join("sources").join("roads");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("roads.txd"), "roads").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("roads").join("mod.json");
        write_test_mod_config(
            &config,
            "roads",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/roads",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("roads", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        fs::create_dir_all(game_root.join("modloader")).fixture("create modloader");
        fs::write(
            game_root.join("modloader").join("modloader.ini"),
            "[Profiles.SAMM_pa.Config]\nParents = Default\n\n[Profiles.SAMM_pa.IgnoreMods]\nroads\n\n[Folder.Config]\nProfile = SAMM_pa\n",
        )
        .fixture("write ini");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        assert!(ini.contains("[Profiles.SAMM_default.Config]\nParents = Default"), "ini was:\n{ini}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_failed_copy_rolls_back_the_files_already_copied()
    {
        #[cfg(windows)]
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = test_root("run_copy_failure_rollback");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("a.txt"), b"new-a").fixture("the test fixture is created before this assertion reads it");
        fs::write(source.join("payload").join("b.txt"), b"new-b").fixture("the test fixture is created before this assertion reads it");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).fixture("the test fixture is created before this assertion reads it");
        fs::write(destination.join("a.txt"), b"old-a").fixture("the test fixture is created before this assertion reads it");
        fs::write(destination.join("b.txt"), b"old-b").fixture("the test fixture is created before this assertion reads it");
        // A file another process holds open without sharing (a running game
        // or tool) cannot be replaced, so the copy fails after `a.txt`.
        let lock = {
            let locked = destination.join("b.txt");
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&locked)
                .fixture("hold the original open without sharing")
        };

        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("writing over a locked destination fails the run")
            .to_string();
        drop(lock);
        assert!(
            !error.contains("preflight"),
            "the run reached the copy stage: {error}"
        );
        let journals = game_root.join(".sa-mod-manager").join("journals");
        let attempted = fs::read_dir(&journals)
            .fixture("the test fixture is created before this assertion reads it")
            .flatten()
            .filter_map(|entry| fs::read_to_string(entry.path()).ok())
            .any(|text| text.contains("a.txt"));
        assert!(attempted, "the journal records the attempted copy");

        assert_eq!(
            fs::read(destination.join("a.txt")).fixture("the test fixture is created before this assertion reads it"),
            b"old-a",
            "an earlier copied file is restored by the rollback"
        );
        assert_eq!(
            fs::read(destination.join("b.txt")).fixture("the test fixture is created before this assertion reads it"),
            b"old-b",
            "the locked original is untouched"
        );
        for entry in fs::read_dir(&destination).fixture("the test fixture is created before this assertion reads it").flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(!name.ends_with(".sa-tmp"), "staged copy left behind: {name}");
        }

        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_run_copies_install_roots_in_their_configured_order()
    {
        // The planner orders an overlay (a chosen variant beside the full tree)
        // after the tree it overlays, and mod.json keeps that order. A run
        // must copy roots in that order rather than re-sort them by source
        // name: `Alt` sorts before `Base`, so a name sort makes the base win.
        let game_root = test_root("run_root_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("Base")).fixture("create fixture");
        fs::create_dir_all(source.join("Alt")).fixture("create fixture");
        fs::write(source.join("Base").join("a.txd"), b"base").fixture("write fixture");
        fs::write(source.join("Base").join("b.txd"), b"base").fixture("write fixture");
        fs::write(source.join("Alt").join("a.txd"), b"alt").fixture("write fixture");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        fs::create_dir_all(config.parent().fixture("config has a parent")).fixture("create fixture");
        let text = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": source.display().to_string(),
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": [
                {"source": "Base", "target": "modloader/m", "kind": "modloader", "enabled": true},
                {"source": "Alt", "target": "modloader/m", "kind": "modloader", "enabled": true}
            ]
        });
        fs::write(&config, text.to_string()).fixture("write fixture");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        materialize_profile_for_run(&game_root, "default").fixture("materialize the profile");

        let deployed = game_root.join("modloader").join("m");
        assert_eq!(
            fs::read(deployed.join("a.txd")).fixture("read overlaid file"),
            b"alt",
            "the later root (the overlay) wins the shared file"
        );
        assert_eq!(fs::read(deployed.join("b.txd")).fixture("read base file"), b"base");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

#[test]
    fn a_winner_rule_never_drops_a_file_its_winner_does_not_provide()
    {
        // `modloader/shared/*.dat -> b` decides which copy of a .dat both
        // mods provide. It suppressed every other mod's copy of any matching
        // file, so `only_a.dat`, which `b` does not have, was installed by
        // nobody.
        let game_root = test_root("run_winner_scope");
        let mut entries = Vec::new();
        for (id, load_order, files) in [
            ("a", FIRST_LOAD_ORDER, vec![("x.dat", "from a"), ("only_a.dat", "only a")]),
            ("b", SECOND_LOAD_ORDER, vec![("x.dat", "from b")]),
        ]
        {
            let source = game_root.join("sources").join(id);
            for (name, text) in files
            {
                fs::create_dir_all(source.join("payload")).fixture("create fixture");
                fs::write(source.join("payload").join(name), text).fixture("write fixture");
            }
            let config = game_root
                .join(".sa-mod-manager")
                .join("mods")
                .join(id)
                .join("mod.json");
            write_test_mod_config(
                &config,
                id,
                &source,
                TestModConfigRoot {
                    source: "payload",
                    target: "modloader/shared",
                },
            );
            let test_profile_entry_value_2 = test_profile_entry(id, TestModState::Enabled, load_order, &config);
            entries.push(test_profile_entry_value_2);
        }
        // b loads last, so load order alone would also pick b for x.dat; put
        // a last to show the rule, not the order, decides the shared file.
        entries[0].load_order = THIRD_LOAD_ORDER;
        let mut extra = BTreeMap::new();
        extra.insert(
            "winners".to_string(),
            serde_json::json!({"modloader/shared/*.dat": "b"}),
        );
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries,
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .fixture("write profile");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        let shared = game_root.join("modloader").join("shared");
        assert_eq!(fs::read_to_string(shared.join("x.dat")).fixture("read"), "from b");
        assert_eq!(
            fs::read_to_string(shared.join("only_a.dat")).fixture("a's file its winner lacks is installed"),
            "only a"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    /// How the left-out mod `b` is absent: disabled, or removed entirely.
    const LEFT_OUT_WINNER_CASES: [(&str, Option<TestModState>); 2] =
        [("disabled", Some(TestModState::Disabled)), ("removed", None)];

    #[test]
    fn a_winner_rule_naming_a_mod_the_run_leaves_out_decides_nothing()
    {
        // The run only knew the files of the mods it deploys, and a claimed
        // winner it did not know counted as providing everything: with `b`
        // disabled or removed, `a`'s copy of x.dat was suppressed and nobody
        // installed it, while preflight said load order would decide.
        for (label, b_state) in LEFT_OUT_WINNER_CASES
        {
            let game_root = test_root(&format!("run_winner_left_out_{label}"));
            let mut entries = Vec::new();
            for (id, load_order, state) in winner_entries(b_state)
            {
                let source = game_root.join("sources").join(id);
                fs::create_dir_all(source.join("payload")).fixture("create fixture");
                fs::write(source.join("payload").join("x.dat"), format!("from {id}"))
                    .fixture("write fixture");
                let config = game_root
                    .join(".sa-mod-manager")
                    .join("mods")
                    .join(id)
                    .join("mod.json");
                write_test_mod_config(
                    &config,
                    id,
                    &source,
                    TestModConfigRoot {
                        source: "payload",
                        target: "modloader/shared",
                    },
                );
                if let Some(state) = state
                {
                    let test_profile_entry_value = test_profile_entry(id, state, load_order, &config);
                    entries.push(test_profile_entry_value);
                }
            }
            let mut extra = BTreeMap::new();
            extra.insert(
                "winners".to_string(),
                serde_json::json!({"modloader/shared/*.dat": "b"}),
            );
            let profile = ProfileJson {
                name: "default".to_string(),
                mods: entries,
                extra,
                ..Default::default()
            };
            write_profile_json_file(
                &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
                &game_root,
                &profile,
            )
            .fixture("write profile");

            materialize_profile_for_run(&game_root, "default").fixture("run");

            assert_eq!(
                fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                    // a panic here is the test's failure signal, and a failed assertion has no caller to recover
                    .unwrap_or_else(|_| panic!("x.dat is installed with b {label}")),
                "from a"
            );
            remove_directory_if_exists(&game_root).fixture("remove fixture");
        }
    }

/// How many mods the fixture profiles.
const WINNER_ENTRY_COUNT: usize = 2;

/// The two mods' entries, with `b` in the absent state the case names.
fn winner_entries(
    b_state: Option<TestModState>,
) -> [(&'static str, i32, Option<TestModState>); WINNER_ENTRY_COUNT]
{
    return [
        ("a", FIRST_LOAD_ORDER, Some(TestModState::Enabled)),
        ("b", SECOND_LOAD_ORDER, b_state),
    ];
}

    #[test]
    fn a_winner_whose_files_are_only_known_once_extracted_still_wins()
    {
        // `b` has no library copy: its package is an archive the run extracts
        // as it copies, so its files cannot be listed beforehand. The rule
        // naming it must still decide the file it provides; treating an
        // unlisted winner as providing nothing let `a` (later in load order)
        // overwrite b's copy.
        use std::io::Write;
        let game_root = test_root("run_winner_archive_package");
        let a_source = game_root.join("sources").join("a");
        fs::create_dir_all(a_source.join("payload")).fixture("create fixture");
        fs::write(a_source.join("payload").join("x.dat"), "from a").fixture("write fixture");
        let a_config = game_root.join(".sa-mod-manager").join("mods").join("a").join("mod.json");
        write_test_mod_config(
            &a_config,
            "a",
            &a_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/shared",
            },
        );
        let archive = game_root.join("downloads").join("b.zip");
        fs::create_dir_all(archive.parent().fixture("downloads")).fixture("create fixture");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).fixture("create archive"));
        zip.start_file("payload/x.dat", zip::write::SimpleFileOptions::default())
            .fixture("start entry");
        zip.write_all(b"from b").fixture("write entry");
        zip.finish().fixture("finish archive");
        let b_config = game_root.join(".sa-mod-manager").join("mods").join("b").join("mod.json");
        fs::create_dir_all(b_config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &b_config,
            serde_json::json!({
                "version": 1,
                "id": "b",
                "package": archive,
                "enabled": true,
                "install_roots": [{"source": "payload", "target": "modloader/shared", "kind": "modloader", "enabled": true}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        let mut extra = BTreeMap::new();
        extra.insert("winners".to_string(), serde_json::json!({"modloader/shared/*.dat": "b"}));
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: vec![
                test_profile_entry("b", TestModState::Enabled, FIRST_LOAD_ORDER, &b_config),
                test_profile_entry("a", TestModState::Enabled, SECOND_LOAD_ORDER, &a_config),
            ],
            extra,
            ..Default::default()
        };
        write_profile_json_file(
            &game_root.join(".sa-mod-manager").join("profiles").join("default.json"),
            &game_root,
            &profile,
        )
        .fixture("write profile");

        materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read_to_string(game_root.join("modloader").join("shared").join("x.dat"))
                .fixture("x.dat is installed"),
            "from b"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_failure_after_the_mods_are_copied_rolls_the_run_back()
    {
        // Steps after the copies (journaling preflight overrides, the final
        // journal sync, reading launch settings) returned their error as is:
        // the game folder stayed modded and nothing said which journal undoes
        // it. Any failure once copying has begun must roll the run back.
        let game_root = test_root("run_fail_after_copy");
        single_payload_mod(&game_root, &[("a.txt", b"modded")]);
        let deployed = game_root.join("modloader").join("m").join("a.txt");
        fs::create_dir_all(deployed.parent().fixture("parent")).fixture("create fixture");
        fs::write(&deployed, b"original").fixture("write fixture");

        super::FAIL_AFTER_COPY.with(|flag| flag.set(true));
        let result = materialize_profile_for_run(&game_root, "default");
        super::FAIL_AFTER_COPY.with(|flag| flag.set(false));

        assert!(result.is_err(), "the injected failure is reported");
        assert_eq!(
            fs::read(&deployed).fixture("read"),
            b"original",
            "the game folder is restored"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_refuses_while_an_interrupted_install_awaits_recovery()
    {
        // A crashed permanent install leaves install.lock and a half-applied
        // game folder. A run over it would back up half-installed files as
        // originals, and recovering the install would then conflict with it.
        let game_root = test_root("run_over_interrupted_install");
        single_payload_mod(&game_root, &[("a.txt", b"a")]);
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx-dead.journal");
        fs::create_dir_all(journal.parent().fixture("parent")).fixture("create fixture");
        fs::write(&journal, "version=1\n").fixture("write fixture");
        fs::write(
            game_root.join(".sa-mod-manager").join("install.lock"),
            format!(
                "version=1\ntxid=tx-dead\njournal={}\npid={}\n",
                escape_value(&journal.display().to_string()),
                u32::MAX
            ),
        )
        .fixture("write the interrupted install's lock");

        let error = materialize_profile_for_run(&game_root, "default")
            .expect_err("a run waits for the interrupted install to be recovered")
            .to_string();
        assert!(error.contains("recover"), "the refusal names the way out: {error}");
        assert!(!game_root.join("modloader").join("m").exists(), "nothing was materialized");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn cleanup_keeps_a_folder_that_existed_before_the_run()
    {
        // Rollback removed every empty parent of a removed file up to the game
        // root, so a folder that was there (empty) before the run was deleted.
        let game_root = test_root("run_keeps_prior_dir");
        single_payload_mod(&game_root, &[("sub/a.txt", b"a")]);
        let prior = game_root.join("modloader").join("m").join("sub");
        fs::create_dir_all(&prior).fixture("create the folder the game already had");

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
        assert!(prior.join("a.txt").is_file());
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

        assert!(!prior.join("a.txt").exists(), "the run's file is removed");
        assert!(prior.is_dir(), "a folder that existed before the run is kept");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

        /// One mod whose payload root is `payload`, deployed to `modloader/m`.
    fn single_payload_mod(game_root: &Path, files: &[(&str, &[u8])]) -> PathBuf
    {
        let source = game_root.join("sources").join("m");
        for (relative, bytes) in files
        {
            let path = source.join("payload").join(relative);
            fs::create_dir_all(path.parent().fixture("parent")).fixture("create fixture");
            fs::write(&path, bytes).fixture("write fixture");
        }
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        return config;
    }

    #[test]
    fn cleanup_removes_a_folder_the_run_created_even_for_a_blocked_file()
    {
        // The copy creates every destination folder up front; a file then
        // blocked (save data is never deployed) left its new folder behind,
        // because rollback only removed folders above files it removed.
        let game_root = test_root("run_removes_created_dir");
        single_payload_mod(&game_root, &[("a.txt", b"a"), ("newdir/GTASAsf1.b", b"save")]);

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");
        assert!(!game_root.join("modloader").join("m").join("newdir").join("GTASAsf1.b").exists());
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");

        assert!(
            !game_root.join("modloader").join("m").join("newdir").exists(),
            "a folder the run created is removed"
        );
        assert!(!game_root.join("modloader").exists(), "so is every folder above it the run created");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_repeated_within_one_second_still_restores_the_original()
    {
        // prepare -> cleanup -> prepare can happen within one second from a
        // script or a host. The second run must journal its own backup of
        // the original rather than inherit the first run's transaction.
        let game_root = test_root("run_same_second");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("a.txt"), b"modded").fixture("write fixture");
        let destination = game_root.join("modloader").join("m");
        fs::create_dir_all(&destination).fixture("create fixture");
        fs::write(destination.join("a.txt"), b"original").fixture("write fixture");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );

        let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
        crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
        let second = materialize_profile_for_run(&game_root, "default").fixture("second run");
        assert_ne!(first, second, "each run has its own journal");
        assert_eq!(fs::read(destination.join("a.txt")).fixture("read"), b"modded");
        crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
        assert_eq!(
            fs::read(destination.join("a.txt")).fixture("read restored"),
            b"original",
            "cleanup of the second run restores the original"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    struct TestModConfigRoot<'a>
    {
        source: &'a str,
        target: &'a str,
    }

    fn write_test_mod_config(
        path: &Path,
        id: &str,
        source_root: &Path,
        root: TestModConfigRoot<'_>,
    )
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        let text = format!(
            concat!(
                "{{\n",
                "  \"version\": 1,\n",
                "  \"id\": \"{}\",\n",
                "  \"package\": \"{}\",\n",
                "  \"source_root\": \"{}\",\n",
                "  \"enabled\": true,\n",
                "  \"install_roots\": [\n",
                "    {{\n",
                "      \"source\": \"{}\",\n",
                "      \"target\": \"{}\",\n",
                "      \"kind\": \"modloader\",\n",
                "      \"enabled\": true\n",
                "    }}\n",
                "  ]\n",
                "}}\n"
            ),
            json_escape(id),
            json_escape(&source_root.display().to_string()),
            json_escape(&source_root.display().to_string()),
            json_escape(root.source),
            json_escape(root.target)
        );
        fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
    }

    fn write_test_profile(game_root: &Path, first_config: &Path, second_config: &Path)
    {
        write_profile_entries(
            game_root,
            &[
                test_profile_entry("first", TestModState::Enabled, FIRST_LOAD_ORDER, first_config),
                test_profile_entry("second", TestModState::Enabled, SECOND_LOAD_ORDER, second_config),
            ],
        );
    }

    #[test]
    fn a_code_page_ini_still_selects_the_profiles_modloader_profile()
    {
        // The run writes its managed section into modloader.ini in the file's
        // own code page. Read back only as UTF-8, a CP1251 ini with a Cyrillic
        // folder name hid that section, and the game was launched on the
        // player's own ModLoader profile, without the run's priorities.
        let game_root = test_root("code_page_launch_profile");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut ini: Vec<u8> = b"[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.SAMM_default.Priority]\r\n".to_vec();
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        ini.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
        ini.extend(b" = 80\r\n");
        fs::write(modloader.join("modloader.ini"), &ini).fixture("write fixture");

        assert_eq!(modloader_run_profile(&game_root, "default").as_deref(), Some("SAMM_default"));
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_run_left_for_a_manual_launch_names_the_modloader_argument_it_needs()
    {
        // `prepare-run` without --launch or --activate wrote the profile's
        // ModLoader section (priorities, IgnoreMods) and said only "launch the
        // game". Started from Steam or its own exe, ModLoader kept its active
        // profile, and none of the run's ModLoader settings applied.
        for activation in [Activation::LeaveInactive, Activation::Activate]
        {
            let game_root = test_root("manual_launch_modprof");
            single_payload_mod(&game_root, &[("a.dff", b"a")]);
            let options = PrepareRunOptions {
                activate: matches!(activation, Activation::Activate),
                ..Default::default()
            };

            let prepared = prepare_run(&game_root, "default", options).fixture("prepare");

            let managed = modloader_managed_profile_name("default");
            let needed = match activation
            {
                Activation::LeaveInactive => vec!["-modprof".to_string(), managed],
                Activation::Activate => Vec::new(),
            };
            assert_eq!(prepared.modloader_launch_args, needed);
            let journal = PathBuf::from(&prepared.journal);
            crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
            remove_directory_if_exists(&game_root).fixture("remove fixture");
        }
    }

    fn write_profile_entries(game_root: &Path, entries: &[ProfileModEntry])
    {
        let profile_path = game_root
            .join(".sa-mod-manager")
            .join("profiles")
            .join("default.json");
        let profile = ProfileJson {
            name: "default".to_string(),
            mods: entries.to_vec(),
            ..Default::default()
        };
        write_profile_json_file(&profile_path, game_root, &profile).fixture("the test fixture is created before this assertion reads it");
    }

    enum TestModState
    {
        Enabled,
        Disabled,
    }

    impl TestModState
    {
        fn as_bool(self) -> bool
        {
            return matches!(self, Self::Enabled);
        }
    }

    fn test_profile_entry(
        id: &str,
        state: TestModState,
        load_order: i32,
        config: &Path,
    ) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: state.as_bool(),
            load_order,
            config: config.to_path_buf(),
            ..Default::default()
        };
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        // Materialization now requires a real-looking GTA install; give the
        // temp root the executable ensure_gta_install checks for.
        fs::write(root.join("gta_sa.exe"), b"").fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
/// More ModLoader folders than ModLoader's default `PriorityLimit` of 100.
const OVERFLOW_FOLDER_COUNT: usize = 120;

    #[test]
    fn cleaning_up_a_run_again_leaves_a_later_run_alone()
    {
        // `cleanup-run` takes a journal path, and every prepare prints a new
        // one, so re-running an earlier cleanup (shell history) names a run
        // that is already rolled back. Its records still matched the files a
        // later run of the same mod deployed, so it rolled that run back and
        // restored its own stale originals over a file the game had updated
        // in between. A journal rolls back once.
        let game_root = test_root("run_cleanup_again");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("shared.txt"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("added.txt"), b"added").fixture("write fixture");
        fs::write(game_root.join("shared.txt"), b"original").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: ".",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let first = materialize_profile_for_run(&game_root, "default").fixture("first run");
        crate::planning::rollback_journal(&first, &game_root).fixture("clean up the first run");
        // A game update changes the original between the two runs.
        fs::write(game_root.join("shared.txt"), b"updated").fixture("update the original");
        let second = materialize_profile_for_run(&game_root, "default").fixture("second run");

        crate::planning::rollback_journal(&first, &game_root)
            .fixture("cleaning up a finished run again is not an error");

        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"modded",
            "the later run's file stays deployed"
        );
        assert!(game_root.join("added.txt").exists(), "and so does the file it added");
        crate::planning::rollback_journal(&second, &game_root).fixture("clean up the second run");
        assert_eq!(
            fs::read(game_root.join("shared.txt")).fixture("read shared"),
            b"updated",
            "the original the game updated comes back, not the older one"
        );
        assert!(!game_root.join("added.txt").exists());
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_skip_pattern_with_a_folder_holds_back_the_file_whatever_the_root()
    {
        // `profile-skip <profile> data/handling.cfg` was matched against the
        // file's path below its root's source. A root whose source is the
        // folder itself (here `payload` -> `data`) places the file as
        // `handling.cfg` below it, so the pattern never matched and the run
        // copied the file the user had asked it to hold back.
        let game_root = test_root("run_skip_folder_pattern");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("handling.cfg"), b"modded").fixture("write fixture");
        fs::write(source.join("payload").join("timecyc.dat"), b"modded").fixture("write fixture");
        fs::create_dir_all(game_root.join("data")).fixture("create fixture");
        fs::write(game_root.join("data").join("handling.cfg"), b"original").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "data",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        crate::workspace::set_profile_skip_file(
            &game_root,
            "default",
            "data/handling.cfg",
            ProfileModActivation::Enabled,
        )
        .fixture("skip the file");

        let journal = materialize_profile_for_run(&game_root, "default").fixture("run");

        assert_eq!(
            fs::read(game_root.join("data").join("handling.cfg")).fixture("read"),
            b"original",
            "the skipped file is not copied"
        );
        assert_eq!(
            fs::read(game_root.join("data").join("timecyc.dat")).fixture("read"),
            b"modded",
            "the rest of the root still is"
        );
        crate::planning::rollback_journal(&journal, &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[cfg(windows)]
    #[test]
    fn cleaning_up_the_earlier_of_two_stacked_runs_names_the_run_to_clean_first()
    {
        // A run prepared over another replaces the earlier run's files, and
        // the earlier run's cleanup then refuses with a bare "changed after
        // this transaction", which does not say that cleaning up the later
        // run first is all it takes.
        let game_root = test_root("stacked_cleanup_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"one").fixture("version one");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
        fs::write(source.join("payload").join("m.txt"), b"two").fixture("version two");
        let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");

        let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
            .expect_err("the earlier run's file was replaced")
            .to_string();

        let later_txid = Path::new(&later.journal)
            .file_stem()
            .and_then(OsStr::to_str)
            .fixture("the later run's id")
            .to_string();
        assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
        rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
        rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn the_earlier_of_two_stacked_runs_waits_even_when_the_later_one_wrote_nothing()
    {
        // A run prepared over another skips every file the earlier one already
        // deployed identically, so its journal holds no record of them, and
        // the earlier run's cleanup found nothing changed: it took those files
        // out from under the later run, which was still recorded as applied
        // over a vanilla folder.
        let game_root = test_root("stacked_identical_cleanup_order");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"one").fixture("write payload");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let earlier = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the earlier run");
        let later = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("the later run");
        let deployed = game_root.join("modloader").join("m").join("m.txt");

        let refused = rollback_journal(Path::new(&earlier.journal), &game_root)
            .expect_err("a later run still counts on the earlier run's files")
            .to_string();

        let later_txid = Path::new(&later.journal)
            .file_stem()
            .and_then(OsStr::to_str)
            .fixture("the later run's id")
            .to_string();
        assert!(refused.contains(&later_txid), "the message names the run to clean up first: {refused}");
        assert!(deployed.is_file(), "the later run keeps its files");
        rollback_journal(Path::new(&later.journal), &game_root).fixture("clean up the later run");
        rollback_journal(Path::new(&earlier.journal), &game_root).fixture("then the earlier one");
        assert!(!deployed.exists(), "both runs are cleaned up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_patch_never_edits_the_managers_own_state()
    {
        // A profile's patches name a target path and apply on every run, and
        // a shared profile bundle carries them. A target inside the manager's
        // `.sa-mod-manager` folder rewrote its own records: the active
        // profile here, or a mod config's source folder or install targets.
        let game_root = test_root("patch_manager_state");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write exe");
        ensure_state(&game_root).fixture("create state");
        let config = game_root.join(".sa-mod-manager").join("mods").join("m").join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        let marker = game_root.join(".sa-mod-manager").join("active-profile");
        fs::write(&marker, "default\n").fixture("select the profile");
        let mut profile = crate::workspace::load_profile_for_edit(&game_root, "default").fixture("profile");
        profile.extra.insert(
            "patches".to_string(),
            serde_json::json!({
                ".SA-Mod-Manager/active-profile": [{"op": "replace-line", "match": "default", "line": "evil"}]
            }),
        );
        crate::workspace::write_profile_json(&game_root, &profile).fixture("save the patch");

        let report = prepare_run(&game_root, "default", PrepareRunOptions::default()).fixture("run");

        assert_eq!(fs::read_to_string(&marker).fixture("read the marker"), "default\n", "the manager's state is untouched");
        let journal = fs::read_to_string(&report.journal).fixture("read the journal");
        assert!(journal.contains("blocked_state="), "the refused patch is recorded: {journal}");
        rollback_journal(Path::new(&report.journal), &game_root).fixture("clean up");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_launch_that_hands_the_game_off_is_cleaned_up_after_the_game()
    {
        // Steam and the Rockstar launcher restart a game started directly,
        // and a launcher starts the game and exits: the process a launch
        // started is not the game. The run was rolled back as soon as that
        // process exited, under the game still starting. Here the game (a
        // copy of cmd waiting about three seconds on ping) is already running
        // from the game folder when the launched process exits at once.
        let game_root = test_root("launch_handoff");
        let source = game_root.join("sources").join("m");
        fs::create_dir_all(source.join("payload")).fixture("create fixture");
        fs::write(source.join("payload").join("m.txt"), b"m").fixture("write fixture");
        let shell = env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".to_string());
        fs::copy(&shell, game_root.join("gta_sa.exe")).fixture("the stand-in game");
        ensure_state(&game_root).fixture("create state");
        let config = game_root
            .join(".sa-mod-manager")
            .join("mods")
            .join("m")
            .join("mod.json");
        write_test_mod_config(
            &config,
            "m",
            &source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/m",
            },
        );
        write_profile_entries(
            &game_root,
            &[test_profile_entry("m", TestModState::Enabled, FIRST_LOAD_ORDER, &config)],
        );
        crate::workspace::set_profile_launch_executable(&game_root, "default", Some(shell))
            .fixture("set launcher");
        crate::workspace::set_profile_launch_args(
            &game_root,
            "default",
            vec!["/C".to_string(), "exit".to_string(), "0".to_string()],
        )
        .fixture("set launch args");
        let started = Instant::now();
        let mut game = Command::new(game_root.join("gta_sa.exe"))
            .args(["/C", "ping", "-n", "4", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .fixture("the game the launcher handed off to");

        prepare_run(
            &game_root,
            "default",
            PrepareRunOptions {
                launch: true,
                ..Default::default()
            },
        )
        .fixture("launch");

        assert!(
            // literal: allow: the fixture value is the specimen under judgment
            started.elapsed() >= Duration::from_secs(2),
            "the run was cleaned up {:?} after the launch, before the game closed",
            started.elapsed()
        );
        assert!(!game_root.join("modloader").join("m").join("m.txt").exists(), "and it was cleaned up");
        game.wait().fixture("the game has closed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn more_modloader_folders_than_the_priority_limit_keep_their_order()
    {
        // ModLoader clamps every priority to `[Folder.Config] PriorityLimit`
        // (100 unless set) and breaks ties by folder name. Spreading 120
        // folders over 100 values tied neighbours, so the folder name, not
        // the profile's load order, decided which of them won.
        let game_root = test_root("priority_limit_overflow");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut entries = Vec::new();
        for index in 0..OVERFLOW_FOLDER_COUNT
        {
            // Names run against load order, so a name tie-break reverses it.
            let id = format!("m{:03}", OVERFLOW_FOLDER_COUNT - index);
            let config = game_root.join(".sa-mod-manager").join("mods").join(&id).join("mod.json");
            let target = format!("modloader/{id}");
            write_test_mod_config(
                &config,
                &id,
                &game_root.join("sources").join(&id),
                TestModConfigRoot {
                    source: "payload",
                    target: &target,
                },
            );
            let load_order = i32::try_from(index).fixture("a small load order");
            let entry = test_profile_entry(&id, TestModState::Enabled, load_order, &config);
            entries.push(entry);
        }
        let rendered = super::render_profile_modloader_ini(
            "",
            "default",
            super::ModloaderRender {
                entries: &entries,
                folder_overrides: &BTreeMap::new(),
                ignore_files: &[],
                modloader_root: &modloader,
            },
        )
        .fixture("render profile")
        .fixture("the profile is rendered");
        let limit = crate::planning::run::modloader_priority_limit(&rendered);
        let priorities = crate::planning::parse_modloader_priorities_for(&rendered, "SAMM_default");
        let in_load_order: Vec<i32> = entries
            .iter()
            .map(|entry| priorities.by_folder.get(&entry.id).copied().unwrap_or_default())
            .collect();
        assert!(
            in_load_order.windows(PAIR_WINDOW).all(|pair| pair[0] < pair[1]),
            "every later folder outranks the one before it: {in_load_order:?}"
        );
        assert!(
            in_load_order.iter().all(|priority| *priority <= limit),
            "ModLoader keeps each priority only up to the ini's limit {limit}: {in_load_order:?}"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_held_modloader_folder_already_in_place_is_ignored_not_ranked()
    {
        // A run skips a mod held for review ("requires review before it can
        // run"), but its ModLoader settings still ranked the mod's folder and
        // never ignored it. A folder already in modloader/ (an adopted mod's)
        // then loaded, at the top priority, the moment the game started.
        let game_root = test_root("held_folder_in_place");
        let held_source = game_root.join("sources").join("held");
        fs::create_dir_all(held_source.join("payload")).fixture("create fixture");
        fs::write(held_source.join("payload").join("roads.txd"), "held").fixture("write fixture");
        ensure_state(&game_root).fixture("create state");
        let held_config = game_root.join(".sa-mod-manager").join("mods").join("held").join("mod.json");
        write_test_mod_config(
            &held_config,
            "held",
            &held_source,
            TestModConfigRoot {
                source: "payload",
                target: "modloader/held_mod",
            },
        );
        let mut config: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&held_config).fixture("read config")).fixture("parse config");
        config["review"] = serde_json::Value::String("needs-review".to_string());
        fs::write(&held_config, config.to_string()).fixture("hold the mod for review");
        write_profile_entries(
            &game_root,
            &[test_profile_entry("held", TestModState::Enabled, FIRST_LOAD_ORDER, &held_config)],
        );
        fs::create_dir_all(game_root.join("modloader").join("held_mod")).fixture("the folder is in place");

        // `--force` is how a run goes ahead past the review hold.
        materialize_profile_for_run_preflighted_with_force(
            &game_root,
            "default",
            Activation::LeaveInactive,
            ForceMode::Forced,
        )
        .fixture("run");

        let ini = fs::read_to_string(game_root.join("modloader").join("modloader.ini"))
            .fixture("the run writes the managed section");
        let priorities = crate::planning::parse_modloader_priorities_for(&ini, "SAMM_default");
        assert!(!priorities.by_folder.contains_key("held_mod"), "a held mod is not ranked:\n{ini}");
        assert!(ini.contains("[Profiles.SAMM_default.IgnoreMods]"), "ini was:\n{ini}");
        assert!(ini.contains("held_mod"), "ModLoader skips the held folder:\n{ini}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn a_folder_priority_pinned_above_the_limit_outranks_the_others()
    {
        // `profile-priority p cara 150` pins a folder above ModLoader's
        // default PriorityLimit (100) so it wins. The pin was clamped to the
        // limit, where the last folder of the load order already sat: the two
        // tied, and ModLoader's folder-name tie-break, not the pin, decided.
        let game_root = test_root("pinned_above_limit");
        let modloader = game_root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut entries = Vec::new();
        for (load_order, id) in ["cara", "carb"].into_iter().enumerate()
        {
            let config = game_root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
            let target = format!("modloader/{id}");
            write_test_mod_config(
                &config,
                id,
                &game_root.join("sources").join(id),
                TestModConfigRoot {
                    source: "payload",
                    target: &target,
                },
            );
            let load_order = i32::try_from(load_order).fixture("a small load order");
            let entry = test_profile_entry(id, TestModState::Enabled, load_order, &config);
            entries.push(entry);
        }
        // literal: allow: the fixture value is the specimen under judgment
        let pinned: BTreeMap<String, i32> = [("cara".to_string(), 150)].into_iter().collect();
        let rendered = super::render_profile_modloader_ini(
            "",
            "default",
            super::ModloaderRender {
                entries: &entries,
                folder_overrides: &pinned,
                ignore_files: &[],
                modloader_root: &modloader,
            },
        )
        .fixture("render profile")
        .fixture("the profile is rendered");
        let limit = crate::planning::run::modloader_priority_limit(&rendered);
        let priorities = crate::planning::parse_modloader_priorities_for(&rendered, "SAMM_default");
        let pinned_folder = priorities.by_folder.get("cara").copied().unwrap_or_default();
        let later_folder = priorities.by_folder.get("carb").copied().unwrap_or_default();
        assert!(
            pinned_folder > later_folder,
            "the pinned folder outranks the later one: cara {pinned_folder}, carb {later_folder}\n{rendered}"
        );
        assert!(pinned_folder <= limit, "ModLoader keeps the pin under the ini's limit {limit}:\n{rendered}");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    #[test]
    fn prepare_run_defaults_to_materialize_only()
    {
        let options = PrepareRunOptions::default();
        assert!(!options.launch, "prepare-run must not auto-launch by default");
        assert!(options.modloader_profile);
    }
}
