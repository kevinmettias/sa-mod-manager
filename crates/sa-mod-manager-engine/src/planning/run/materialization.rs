//! Materializing a profile into a journaled run, and rolling the run back when any step after the first copy fails.

use super::super::copy_journal::{
    sync_journal, write_journal_preamble,
};
use super::super::transaction_claim::{ClaimedTransaction, claim_transaction, create_claimed_journal};
use super::{log_warn, log_info, Path, Activation, ForceMode, PathBuf, AppError, preflight_profile, ensure_supported_install, ensure_state, Write, escape_value, profile_manifest_hash, record_deploy_event, WinnerRules, apply_profile_mods_for_run, RunPaths, RunRules, apply_profile_patches_for_run, FolderLoaderPriorityRunContext, write_folder_loader_priorities_for_run, ProfileJson, BTreeSet, normalize_path, RunApplyState, safe_name, fs, unix_now, rollback_journal};
use crate::planning::{DeploymentExecution, DeploymentLedger, ProfileDeployment, resolve_profile_deployment};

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
pub fn materialize_profile_for_run_preflighted_with_force(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    force: ForceMode,
) -> Result<PathBuf, AppError>
{
    let _packages = crate::planning::hold_packages();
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
    pub(super) static FAIL_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test-only: die after the mod copies, as a killed process or a machine
    /// going down does: nothing after this point runs, a rollback included.
    // this is a test-only hook read once per step, and a Cell is the lightest state a static can hold
    pub(super) static CRASH_AFTER_COPY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A no-op outside tests; see [`FAIL_AFTER_COPY`].
pub(super) fn after_copy_failpoint() -> Result<(), AppError>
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
pub(super) fn materialize_profile_for_run_inner(
    game_root: &Path,
    profile_name: &str,
    activate: Activation,
    overrides: &[String],
) -> Result<PathBuf, AppError>
{
    let _packages = crate::planning::hold_packages();
    ensure_supported_install(game_root)?;
    ensure_state(game_root)?;
    // A crashed permanent install leaves a half-applied folder and its lock.
    // A run over it would back up half-installed files as originals, and
    // recovering the install would then conflict with the run.
    if let Some(interrupted) = super::super::install_lock::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted and is not yet recovered; run `recover --game {}` before starting a run",
            interrupted.txid,
            game_root.display()
        )));
    }
    super::deployment_plan::validate_deployment_plan(game_root, profile_name, false)?;
    // Entries, order and winners are settled before anything is written: a
    // package strategy that fails or answers wrongly refuses the run here.
    let planned = resolve_profile_deployment(game_root, profile_name)?;
    validate_profile_mods(&planned.profile)?;
    let context = crate::game::GameContext::resolve(game_root);
    let deployment_strategy = context
        .deployment_strategy()
        .unwrap_or(crate::game::DeploymentStrategy::Copy);
    if !deployment_strategy.supports_journaled_materialization()
    {
        let name = context
            .game_identity()
            .or_else(|| context.metadata().and_then(|metadata| metadata.name.clone()))
            .unwrap_or_else(|| "game".to_string());
        return Err(AppError::Usage(format!(
            "adapter {} selects deployment strategy `{}` this run cannot materialize; launch it through the VFS overlay",
            name,
            deployment_strategy.id()
        )));
    }
    let deployment = DeploymentExecution::for_strategy(game_root, deployment_strategy)?;
    super::settle_save_names_for_run(&planned.profile.mods, game_root)?;
    let winner_provides = planned.winner_provides(game_root)?;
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
        crate::model::DeployEventKind::Prepared,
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

    let ledger = DeploymentLedger::default();
    let paths = RunPaths { game_root, backup_root: &run_state.backup_root, ledger: &ledger };
    let ProfileDeployment { profile, skip_files, winners } = planned;
    let winner_rules = WinnerRules {
        claims: &winners,
        provides: &winner_provides,
    };
    let materialize_result = apply_profile_mods_for_run(
        &profile.mods,
        paths,
        &mut journal,
        RunRules {
            skip_files: &skip_files,
            winners: &winner_rules,
            deployment: &deployment,
        },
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

    // A semantic merge replaces the copy that won, before any patch edits it.
    let merge_result = super::semantic_merges::apply_semantic_merges_for_run(
        &context,
        profile_name,
        paths,
        &mut journal,
    );
    if let Err(err) = merge_result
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
        paths,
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
    // Nothing is written for a game without a runtime that declares
    // `folder-priorities` and a config file.
    let priority_context = FolderLoaderPriorityRunContext {
        entries: &profile.mods,
        profile_name,
        game_root,
        backup_root: &run_state.backup_root,
        ledger: &ledger,
        activate: activate.is_active(),
    };
    let settled = write_folder_loader_priorities_for_run(priority_context, &mut journal)
        .and_then(|()| return super::mod_copy::fill_archives_for_run(paths, &mut journal, &deployment));
    if let Err(err) = settled
    {
        return Err(rollback_failed_materialization(
            game_root,
            &run_state.journal_path,
            journal,
            err,
        ));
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
    if let Err(err) = super::super::hash_cache::flush_hash_cache(game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    log_info!("prepared ephemeral run: {profile_name}");
    log_info!("journal: {}", run_state.journal_path.display());
    return Ok(run_state.journal_path);
}

/// Refuse a deployment whose entries name one mod or one config twice, or a
/// config that is not there.
pub(super) fn validate_profile_mods(profile: &ProfileJson) -> Result<(), AppError>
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

pub(super) fn create_run_state(game_root: &Path, profile_name: &str) -> Result<RunApplyState, AppError>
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

pub(super) fn write_run_journal_header(journal: &mut fs::File, header: RunJournalHeader<'_>) -> Result<(), AppError>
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

pub(super) struct RunJournalHeader<'a>
{
    pub(super) txid: &'a str,
    pub(super) profile_name: &'a str,
    pub(super) game_root: &'a Path,
}

/// Roll back a partially-materialized run and return the error to surface.
///
/// Returns the original `materialize_error` when rollback succeeds, or a
/// combined error when rollback itself fails. Returning [`AppError`] directly
/// (rather than `Result`) makes "this function always yields an error" a
/// type-level guarantee, so the caller needs no `unreachable!`.
pub(super) fn rollback_failed_materialization(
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
