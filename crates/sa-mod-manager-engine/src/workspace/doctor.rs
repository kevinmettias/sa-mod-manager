use crate::prelude::*;

mod report;
mod finding_draft;
mod in_words;
mod environment_profile;
mod saves;
mod manager_records;
mod game_version_compat;
mod runtime_layer;
mod steam_and_special_k;
mod compatibility;
mod library;
mod active_profile;
mod diagnosis;
mod package_checks;
mod wire_findings;
mod last_run;
mod run_content;
mod put_aside;

pub use self::report::{Severity, Fact, Finding, DoctorReport};
use self::report::{DoctorReportSeed, summarize_findings};
use self::finding_draft::FindingDraft;
use self::environment_profile::{collect_orphaned_environment_findings,
    collect_environment_deployment_findings,
    latest_environment_session,
    report_environment_session_as_last_run,
    is_environment_session_newer,
};
use self::environment_profile::report_special_k_local;
pub(crate) use self::environment_profile::environment_runtime_root;
use self::saves::{
    collect_bound_save_set_findings,
    collect_save_set_findings,
    collect_save_session_findings,
    collect_save_findings,
};
use self::manager_records::{
    collect_version_history_findings,
    collect_bootstrap_install_findings,
    collect_trash_findings,
    collect_state_backup_findings,
    collect_local_package_findings,
};
use self::game_version_compat::collect_game_compat_findings;
use self::runtime_layer::collect_runtime_layer_findings;
use self::runtime_layer::{library_bootstrap_providers, provider_hint};
use self::steam_and_special_k::collect_environment_integration_findings;
use self::compatibility::collect_compatibility_findings;
use self::library::collect_library_findings;
use self::active_profile::{
    collect_profile_source_findings,
    collect_winner_findings,
    collect_step_choice_findings,
    collect_launch_target_findings,
};
use self::package_checks::{
    collect_declared_findings, collect_missing_runtime_findings, collect_package_problem_findings,
};
use self::wire_findings::tool_findings;
pub use self::last_run::print_last_run;
use self::last_run::{collect_run_findings, MAX_LOG_TAIL_BYTES};
use self::run_content::RunContent;

/// How many sample items each kind of finding lists as evidence.
const EVIDENCE_LIMIT: usize = 5;
/// Sample limits for provider, changed-file and conflict evidence.
const PROVIDER_SAMPLE_LIMIT: usize = 3;

/// Collect the current health report. Read-only: this never mutates the game or
/// manager state; `--fix` is a separate, explicit action.
pub fn collect_doctor_report(game_root: &Path) -> Result<DoctorReport, AppError>
{
    let runtime_root = environment_runtime_root(game_root)
        .unwrap_or_else(|| game_root.to_path_buf());
    let run = RunContent::of_active_profile(game_root);
    let mut report = collect_adapter_doctor_report(game_root, &runtime_root, &run)?;
    // Adapter-independent: a broken in-place package is a health problem for
    // any game, and the development loop depends on the source folder existing.
    let mut findings = Vec::new();
    collect_package_problem_findings(game_root, &mut findings);
    collect_local_package_findings(game_root, &mut findings);
    collect_environment_deployment_findings(
        game_root,
        &report.profile,
        &mut findings,
    );
    collect_version_history_findings(game_root, &mut findings);
    collect_save_set_findings(game_root, &mut findings);
    collect_bound_save_set_findings(game_root, &report.profile, &mut findings);
    report.append_findings(findings);
    let special_k_root = default_special_k_roots()
        .into_iter()
        .find(|path| path.is_dir());
    // These read the findings already present (including adapter findings), so
    // a runtime file the adapter already named is not reported twice.
        collect_environment_integration_findings(
        game_root,
        special_k_root.as_deref(),
        &mut report.findings,
    );
    collect_runtime_layer_findings(game_root, &runtime_root, &mut report.findings);
    collect_compatibility_findings(game_root, &runtime_root, &mut report.findings);
    collect_bootstrap_install_findings(game_root, &mut report.findings);
        collect_game_compat_findings(game_root, &mut report.findings);
    collect_trash_findings(game_root, &mut report.findings);
    collect_orphaned_environment_findings(game_root, &mut report.findings);
    collect_state_backup_findings(game_root, &mut report.findings);
    collect_save_session_findings(game_root, &mut report.findings);
    report.latest_session = latest_environment_session(game_root, &report.profile);
    report.environment_root = environment_runtime_root(game_root)
        .map(|path| path.display().to_string());
    report_environment_session_as_last_run(&mut report);
        report_special_k_local(&mut report, game_root);
    // These collectors append directly so they can see (and not repeat) the
    // adapter's findings; recompute the summary so it counts them too.
    report.safe_fixes = crate::workspace::waiting_safe_fixes(game_root, &report.profile);
    self::put_aside::mark_put_aside(game_root, &mut report.findings);
    report.summary = summarize_findings(&report.findings);
    return Ok(report);
}

pub(super) fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

/// Hint naming imported mods that provide a missing runtime file, when any do.
pub(super) fn imported_provider_hint(game_root: &Path, names: &[&str]) -> Option<String>
{
    let providers = library_bootstrap_providers(game_root, names);
    if providers.is_empty()
    {
        return None;
    }
    return Some(provider_hint(game_root, &providers));
}

/// The findings about the game itself. Every game takes the same path: its
/// package's own doctor, what the package declares as data, and then what the
/// manager knows about its profile, runs and saves.
fn collect_adapter_doctor_report(
    game_root: &Path,
    runtime_root: &Path,
    run: &RunContent,
) -> Result<DoctorReport, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let mut findings = Vec::new();
    let mut activated_profile = None;
    let recognized = context.has_resolved_game();
    if recognized
    {
        let diagnosis = self::diagnosis::diagnose(game_root, runtime_root, run);
        findings.extend(diagnosis.findings);
        activated_profile = diagnosis.activated_profile;
        if let Some(spec) = context.diagnostics_spec()
        {
            collect_declared_findings(game_root, &spec, run, &mut findings);
        }
        collect_missing_runtime_findings(game_root, runtime_root, run, &mut findings);
        run.report_what_it_brings(runtime_root, &mut findings);
        run.report_plugins_that_do_not_start(game_root, &mut findings);
    }
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    let mut latest_journal = None;
    let mut last_run = None;
    if recognized
    {
        collect_launch_target_findings(game_root, runtime_root, &mut findings);
        let run = collect_run_findings(game_root, &mut findings);
        latest_journal = run.latest_journal;
        last_run = run.last_run;
    }
    collect_profile_source_findings(game_root, &mut findings);
    if recognized
    {
        collect_save_findings(game_root, &mut findings);
    }
    return Ok(DoctorReport::new(DoctorReportSeed {
        game_root,
        profile: read_active_profile(game_root),
        activated_profile,
        findings,
        latest_journal,
        last_run,
    }));
}

#[cfg(test)]
mod tests;
