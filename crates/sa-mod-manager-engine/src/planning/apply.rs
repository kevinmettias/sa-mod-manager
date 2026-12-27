// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

use super::copy_journal::{CopyPolicy, DeploymentExecution, DeploymentLedger, apply_copy_tree_with_journal_and_policy, apply_owed_archive_edits, sync_journal, write_journal_preamble};
use super::install_lock::{acquire_install_lock, release_install_lock};

use super::transaction_claim::{ClaimedTransaction, claim_transaction, create_claimed_journal};

/// Apply an install plan, recording any forced preflight overrides in the
/// install journal so a review bypass is auditable after the fact.
pub fn apply_install_plan_with_overrides(
    package: &Path,
    plan: &InstallPlan,
    preflight_overrides: &[String],
) -> Result<(), AppError>
{
    let _packages = crate::planning::hold_packages();
    ensure_supported_install(&plan.game_root)?;
    if plan.operations.is_empty()
    {
        return Err(AppError::Usage("install plan has no operations".to_string()));
    }
    // A live run's files are in the game folder while it holds the run lock;
    // an install now would back them up as originals. Holding the lock for the
    // whole install also keeps a run from starting over a half-applied one.
    let run_lock = super::run_lock::acquire_run_lock(&plan.game_root)?;
    // A run prepared without a launch stays applied after it releases the
    // lock, until `cleanup-run`; the same holds for its files.
    let applied = super::deploy_history::applied_runs(&plan.game_root);
    if !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before a permanent install",
            applied.join(", ")
        )));
    }

    // A strategy that cannot leave files in the game folder refuses here,
    // before the install claims or extracts anything.
    let deployment = DeploymentExecution::for_permanent_files(&plan.game_root)?;
    // An archive is unpacked into the manager's own staging folder, whose files
    // nobody else edits. A package that is a folder is the user's.
    let deployment = if package.is_dir() { deployment.without_links() } else { deployment };

    let install_state = create_install_state(package, plan)?;
    // Claim the game folder before the destructive copy loop: blocks a second
    // concurrent install and refuses if a previous install is still unrecovered.
    acquire_install_lock(
        &plan.game_root,
        &install_state.txid,
        &install_state.journal_path,
        &run_lock,
    )?;
    let apply_result = apply_locked_install(package, plan, &install_state, &deployment, preflight_overrides);
    let result = finish_install(&plan.game_root, &install_state, apply_result);
    if result.is_ok()
        && let Err(err) = super::hash_cache::flush_hash_cache(&plan.game_root)
    {
        log_warn!("could not persist the hash cache: {err}");
    }
    return result;
}

fn create_install_state(package: &Path, plan: &InstallPlan) -> Result<InstallApplyState, AppError>
{
    ensure_state(&plan.game_root)?;
    let ClaimedTransaction {
        txid,
        journal_path,
        backup_root,
    } = claim_transaction(&plan.game_root, &plan.package_id)?;
    let staging_root = staging_root_for_install(package, plan)?;
    return Ok(InstallApplyState {
        txid,
        journal_path,
        backup_root,
        staging_root,
    });
}

fn staging_root_for_install(package: &Path, plan: &InstallPlan) -> Result<PathBuf, AppError>
{
    return if package.is_dir() {
        Ok(package.to_path_buf())
    } else {
        extract_archive_to_named_staging(package, &plan.game_root, &plan.package_id)
    };
}

fn apply_locked_install(
    package: &Path,
    plan: &InstallPlan,
    install_state: &InstallApplyState,
    deployment: &DeploymentExecution,
    preflight_overrides: &[String],
) -> Result<(), AppError>
{
    let mut journal =
        create_claimed_journal(&install_state.journal_path).context("create install journal")?;
    write_install_journal_header(&mut journal, package, plan, &install_state.txid)?;
    for reason in preflight_overrides
    {
        writeln!(journal, "preflight_override={}", escape_value(reason))?;
    }

    settle_save_names_for_install(plan, &install_state.staging_root)?;
    let ledger = DeploymentLedger::default();
    let mut copy_context = CopyJournalContext {
        game_root: &plan.game_root,
        backup_root: &install_state.backup_root,
        journal: &mut journal,
        deployment: deployment.clone(),
        ledger: &ledger,
    };
    for operation in &plan.operations
    {
        apply_install_operation(operation, plan, &install_state.staging_root, &mut copy_context)?;
    }
    apply_owed_archive_edits(&mut copy_context)?;
    return sync_journal(&mut journal);
}

/// Refuse an install before it copies anything when the game's save strategy
/// cannot say which of the package's files are saves.
fn settle_save_names_for_install(plan: &InstallPlan, staging_root: &Path) -> Result<(), AppError>
{
    return super::save_names::settle_save_names(&plan.game_root, || {
        return plan
            .operations
            .iter()
            .filter(|operation| return operation.target_kind != TargetKind::BOOTSTRAP)
            .map(|operation| return Ok(staging_root.join(path_from_package_root(&operation.source_root)?)))
            .collect();
    });
}

fn write_install_journal_header(
    journal: &mut fs::File,
    package: &Path,
    plan: &InstallPlan,
    txid: &str,
) -> Result<(), AppError>
{
    write_journal_preamble(journal, &plan.game_root)?;
    writeln!(journal, "txid={}", escape_value(txid))?;
    writeln!(journal, "package_id={}", escape_value(&plan.package_id))?;
    writeln!(
        journal,
        "package={}",
        escape_value(&package.display().to_string())
    )?;
    writeln!(journal, "profile={}", escape_value(&plan.profile))?;
    writeln!(journal, "created_unix={}", unix_now())?;
    return Ok(());
}

fn apply_install_operation(
    operation: &InstallOperation,
    plan: &InstallPlan,
    staging_root: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    if operation.target_kind == TargetKind::BOOTSTRAP
    {
        writeln!(
            context.journal,
            "blocked_bootstrap={}|{}",
            escape_value(&operation.source_root),
            escape_value(&operation.target_root.display().to_string())
        )?;
        log_warn!("blocked bootstrap operation: {}", operation.source_root);
        return Ok(());
    }

    let source_abs = staging_root.join(path_from_package_root(&operation.source_root)?);
    if !source_abs.exists()
    {
        writeln!(
            context.journal,
            "missing_source={}",
            escape_value(&source_abs.display().to_string())
        )?;
        return Ok(());
    }

    // An install has one source and no profile, so nothing is skipped or won;
    // the policy names the package to a strategy plugin.
    let policy = CopyPolicy {
        skip: &[],
        winners: None,
        winner_provides: None,
        mod_id: &plan.package_id,
    };
    return apply_copy_tree_with_journal_and_policy(
        &source_abs,
        &operation.target_root,
        context,
        Some(&policy),
    );
}

fn finish_install(
    game_root: &Path,
    install_state: &InstallApplyState,
    apply_result: Result<(), AppError>,
) -> Result<(), AppError>
{
    return match apply_result {
        Ok(()) => finish_successful_install(game_root, install_state),
        Err(err) => recover_failed_install(game_root, install_state, err),
    };
}

fn finish_successful_install(
    game_root: &Path,
    install_state: &InstallApplyState,
) -> Result<(), AppError>
{
    release_install_lock(game_root)?;
    log_info!("installed transaction: {}", install_state.txid);
    log_info!("journal: {}", install_state.journal_path.display());
    log_info!("backups: {}", install_state.backup_root.display());
    return Ok(());
}

fn recover_failed_install(
    game_root: &Path,
    install_state: &InstallApplyState,
    install_error: AppError,
) -> Result<(), AppError>
{
    use super::rollback::rollback_journal;
    // Roll the partial changes back automatically so a failed install leaves a
    // clean game folder. If rollback itself fails, keep the lock so `recover`
    // can retry once the underlying problem is resolved.
    let rollback_result = if install_state.journal_path.exists() {
        rollback_journal(&install_state.journal_path, game_root)
    } else {
        Ok(())
    };
    return match rollback_result {
        Ok(()) => {
            release_install_lock(game_root)?;
            Err(install_error)
        }
        Err(rollback_error) => Err(AppError::Usage(format!(
            "install failed: {install_error}; automatic rollback also failed: {rollback_error}; run `recover --game {}` after resolving the issue",
            game_root.display()
        ))),
    };
}

#[cfg(test)]
mod strategy_tests;

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_permanent_install_waits_for_a_live_run()
    {
        // A run's files are in the game while it holds the run lock. An
        // install now would back them up as "originals": the run's cleanup
        // then conflicts, and undoing the install restores mod files.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-install-during-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("Pack");
        fs::create_dir_all(package.join("modloader").join("pack")).fixture("create fixture");
        fs::write(package.join("modloader").join("pack").join("a.dff"), b"a").fixture("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game_root).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);

        let run = crate::planning::acquire_run_lock(&game_root).fixture("a run is live");
        let refused = apply_install_plan_with_overrides(&package, &plan, &[]);
        assert!(refused.is_err(), "the install waits for the run");
        assert!(!game_root.join("modloader").exists(), "nothing was installed");
        drop(run);

        apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install once the run ends");
        let installed = collect_files_recursive(&game_root.join("modloader")).fixture("list modloader");
        assert!(
            installed.iter().any(|file| file.file_name().is_some_and(|name| name == "a.dff")),
            "the install proceeds once the run has ended: {installed:?}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_permanent_install_waits_for_a_prepared_run_to_be_cleaned_up()
    {
        // `prepare-run` without `--launch` leaves its run applied and releases
        // the run lock: the player starts the game and runs `cleanup-run`
        // later. An install then backed the run's mod files up as originals,
        // so its uninstall would put mod files back, and the run's cleanup
        // refused because its files had changed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-install-over-prepared-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("Pack");
        fs::create_dir_all(package.join("modloader").join("pack")).fixture("create fixture");
        fs::write(package.join("modloader").join("pack").join("a.dff"), b"a").fixture("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game_root).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        ensure_state(&game_root).fixture("state");
        let journal = state_directory(&game_root).join("journals").join("run-default-1.journal");
        fs::create_dir_all(journal.parent().fixture("journals")).fixture("create journals");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&game_root, crate::model::DeployEventKind::Prepared, "default", &journal).fixture("record prepare");

        let refused = apply_install_plan_with_overrides(&package, &plan, &[]);

        assert!(refused.is_err(), "the install waits for the prepared run");
        assert!(!game_root.join("modloader").exists(), "nothing was installed");
        crate::planning::record_deploy_event(&game_root, crate::model::DeployEventKind::RolledBack, "", &journal).fixture("record cleanup");
        apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install once the run is cleaned up");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
