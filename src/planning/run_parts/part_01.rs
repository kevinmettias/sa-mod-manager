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
    DIRECTORIES_JOURNALED, winner_destination_key,
    CopyPolicy, WinnerFiles, WinnerProvides, apply_copy_tree_with_journal_and_policy,
    apply_generated_bytes_with_journal, sync_journal,
};
use super::rollback::rollback_journal;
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
}

pub(crate) fn prepare_run(
    game_root: &Path,
    profile_name: &str,
    options: PrepareRunOptions,
) -> Result<PrepareRunReport, AppError>
{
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
    // Record the deploy now, while it is in place: a launched run is rolled
    // back (and records "rolled-back") inside this call, so recording it
    // afterwards made the history end in "prepared" for a run long gone.
    if let Err(err) = super::deploy_history::record_deploy_event(
        game_root,
        "prepared",
        profile_name,
        &journal_path,
    )
    {
        log_warn!("could not record deploy history: {err}");
    }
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
    // The variant and launcher were resolved and validated before materializing.
    let (launch_variant, launch_launcher) = launch_target.unwrap_or_default();
    let status_result = launch_game_and_wait_from_arguments(GameLaunch {
        game_root,
        variant: launch_variant.as_deref(),
        launcher: launch_launcher.as_deref(),
        args: &launch_args,
        env: &launch_env,
    });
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
    let rollback_result = rollback_journal(&journal_path, game_root);
    let report = PrepareRunReport {
        profile: profile_name.to_string(),
        journal: journal_path.display().to_string(),
        overrides: preflight.overrides,
        launched: true,
        launch_args,
    };
    finish_launched_run(launch_result, rollback_result, &journal_path)?;
    return Ok(report);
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

struct RunOutcomeContext<'a>
{
    game_root: &'a Path,
    journal_path: &'a Path,
    profile_name: &'a str,
    launch_args: &'a [String],
    started_unix: u64,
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
thread_local! {
    /// Test-only: fail the step that follows the mod copies, standing in for
    /// an I/O error there (a full disk while journaling, a lost handle).
    static FAIL_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A no-op outside tests; see [`FAIL_AFTER_COPY`].
fn after_copy_failpoint() -> Result<(), AppError>
{
    #[cfg(test)]
    if FAIL_AFTER_COPY.with(std::cell::Cell::get)
    {
        return Err(AppError::Tool("injected failure after the mod copies".to_string()));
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
    let activate = activate.is_active();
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
    write_run_journal_header(&mut journal, RunJournalHeader { txid: &run_state.txid, profile_name })?;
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

/// One profile patch rendered against the file now at `dest`: the bytes to
/// write when it changed anything, in the file's own encoding. A run and an
/// environment build both render through here, so both deploy the same file.
pub(crate) struct RenderedProfilePatch
{
    pub(crate) content: Option<Vec<u8>>,
    pub(crate) applied: usize,
    pub(crate) unmatched: Vec<String>,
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
    writeln!(journal, "version=1")?;
    writeln!(journal, "{DIRECTORIES_JOURNALED}")?;
    writeln!(journal, "txid={}", escape_value(txid))?;
    writeln!(journal, "profile={}", escape_value(profile_name))?;
    writeln!(journal, "mode=ephemeral-run")?;
    writeln!(journal, "created_unix={}", unix_now())?;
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
        let install_root_relative_value = install_root_relative(&file, &source, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        if should_skip_file(skip_files, &install_root_relative_value)
        {
            continue;
        }
        let destination = install_root_destination(&file, &source, &target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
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

/// The profile's `winners` rules (target pattern → mod id), as a run reads
/// them.
pub(crate) fn profile_winners(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return extract_profile_winners(&profile.extra);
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
pub(crate) fn mod_config_deploys(config: &ModConfigJson) -> bool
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
