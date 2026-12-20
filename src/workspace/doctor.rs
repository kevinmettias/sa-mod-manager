use crate::prelude::*;

mod report;
mod finding_draft;
mod environment_profile;
mod saves;
mod manager_records;
mod game_version_compat;
mod runtime_layer;
mod steam_and_special_k;
#[cfg(feature = "game-doctors")]
mod saints_row;
#[cfg(feature = "game-doctors")]
mod gta_v;
#[cfg(feature = "game-doctors")]
mod gta_iv;
#[cfg(feature = "game-doctors")]
mod script_hook_log;
mod library;
mod active_profile;
#[cfg(feature = "game-doctors")]
mod gta_sa_install;
#[cfg(feature = "game-doctors")]
mod unmanaged_modloader_folders;
#[cfg(feature = "game-doctors")]
mod modloader_ini;
#[cfg(feature = "game-doctors")]
mod modloader_log;
mod last_run;

pub(crate) use self::report::{Severity, Finding, DoctorReport};
use self::report::{DoctorReportSeed, summarize_findings};
use self::finding_draft::FindingDraft;
use self::environment_profile::{collect_orphaned_environment_findings,
    collect_environment_deployment_findings,
    latest_environment_session,
    report_environment_session_as_last_run,
    is_environment_session_newer,
    report_special_k_local,
};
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
#[cfg(feature = "game-doctors")]
use self::runtime_layer::{library_bootstrap_providers, provider_hint};
use self::steam_and_special_k::collect_environment_integration_findings;
#[cfg(feature = "game-doctors")]
use self::saints_row::collect_saints_row_doctor;
#[cfg(feature = "game-doctors")]
use self::gta_v::collect_gta_v_doctor;
#[cfg(feature = "game-doctors")]
use self::gta_iv::collect_gta_iv_doctor;
use self::library::collect_library_findings;
use self::active_profile::{
    collect_profile_source_findings,
    collect_winner_findings,
    collect_step_choice_findings,
    collect_launch_target_findings,
};
#[cfg(feature = "game-doctors")]
use self::gta_sa_install::{
    collect_baseline_findings,
    collect_dependency_findings,
    collect_infrastructure_findings,
    collect_version_findings,
    collect_cleo_findings,
};
#[cfg(feature = "game-doctors")]
use self::unmanaged_modloader_folders::collect_unmanaged_modloader_findings;
#[cfg(feature = "game-doctors")]
use self::modloader_ini::{collect_modloader_stale_findings, collect_modloader_ini_findings};
#[cfg(feature = "game-doctors")]
use self::modloader_log::collect_modloader_log_findings;
pub(crate) use self::last_run::print_last_run;
#[cfg(feature = "game-doctors")]
use self::last_run::{collect_run_findings, MAX_LOG_TAIL_BYTES};

/// How many sample items each kind of finding lists as evidence.
const EVIDENCE_LIMIT: usize = 5;
/// Sample limits for provider, changed-file and conflict evidence.
const PROVIDER_SAMPLE_LIMIT: usize = 3;

/// Collect the current health report. Read-only: this never mutates the game or
/// manager state; `--fix` is a separate, explicit action.
pub(crate) fn collect_doctor_report(game_root: &Path) -> Result<DoctorReport, AppError>
{
    let runtime_root = environment_runtime_root(game_root)
        .unwrap_or_else(|| game_root.to_path_buf());
    let mut report = collect_adapter_doctor_report(game_root, &runtime_root)?;
    // Adapter-independent: a broken in-place package is a health problem for
    // any game, and the development loop depends on the source folder existing.
    let mut findings = Vec::new();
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
    report.summary = summarize_findings(&report.findings);
    return Ok(report);
}

/// Mapping from extracted game-doctor findings onto the manager's report type.
#[cfg(feature = "game-doctors")]
pub(super) fn map_game_doctor_findings(
    raw: Vec<sa_mod_manager_game_doctors::Finding>,
) -> Vec<Finding>
{
    return raw
        .into_iter()
        .map(|finding| {
            let severity = match finding.severity
            {
                sa_mod_manager_game_doctors::Severity::Info => Severity::Info,
                sa_mod_manager_game_doctors::Severity::Warning => Severity::Warning,
                sa_mod_manager_game_doctors::Severity::Error => Severity::Error,
            };
            Finding {
                id: finding.id,
                severity,
                category: finding.category,
                title: finding.title,
                detail: finding.detail,
                evidence: finding.evidence,
                suppressed: finding.suppressed,
                suggested_fix: finding.suggested_fix,
            }
        })
        .collect();
}

/// Hint naming imported mods that provide a missing runtime file, when any do.
#[cfg(feature = "game-doctors")]
pub(super) fn imported_provider_hint(game_root: &Path, names: &[&str]) -> Option<String>
{
    let providers = library_bootstrap_providers(game_root, names);
    if providers.is_empty()
    {
        return None;
    }
    return Some(provider_hint(game_root, &providers));
}

fn collect_adapter_doctor_report(
    game_root: &Path,
    runtime_root: &Path,
) -> Result<DoctorReport, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if context.install.is_none() && context.external_install().is_some()
    {
        let spec = context
            .diagnostics_spec()
            .unwrap_or_else(|| crate::capabilities::package_store::DiagnosticsSpec::default());
        return Ok(collect_external_package_doctor(game_root, &spec));
    }
    #[cfg(feature = "game-doctors")]
    {
        if let Some(install) = context.install.as_ref()
        {
            match context.doctor_profile()
            {
                Some("rage-iv") => return Ok(collect_gta_iv_doctor(game_root, install)),
                Some("rage-v") => return Ok(collect_gta_v_doctor(game_root, install)),
                Some(profile @ ("volition-juiced" | "volition-legacy" | "volition-remastered")) =>
                {
                    return Ok(collect_saints_row_doctor(game_root, install, profile));
                }
                _ => {}
            }
        }
        if context.install.is_none() || !context.has_modloader_runtime()
        {
            let mut findings = Vec::new();
            collect_library_findings(game_root, &mut findings);
            collect_winner_findings(game_root, &mut findings);
            collect_step_choice_findings(game_root, &mut findings);
            collect_profile_source_findings(game_root, &mut findings);
            let profile = read_active_profile(game_root);
            return Ok(DoctorReport::new(DoctorReportSeed {
                game_root,
                profile,
                activated_profile: None,
                findings,
                latest_journal: None,
                last_run: None,
            }));
        }
        let mut findings = Vec::new();
        collect_infrastructure_findings(game_root, runtime_root, &mut findings);
        collect_version_findings(runtime_root, &mut findings);
        collect_cleo_findings(runtime_root, &mut findings);
        collect_modloader_log_findings(runtime_root, &mut findings);
        let activated_profile = collect_modloader_ini_findings(game_root, runtime_root, &mut findings);
        let run = collect_run_findings(game_root, &mut findings);
        let latest_journal = run.latest_journal;
        let last_run = run.last_run;
        collect_dependency_findings(runtime_root, &mut findings);
        collect_baseline_findings(game_root, &mut findings);
        collect_modloader_stale_findings(game_root, &mut findings);
        collect_unmanaged_modloader_findings(game_root, runtime_root, &mut findings);
        collect_library_findings(game_root, &mut findings);
        collect_winner_findings(game_root, &mut findings);
        collect_step_choice_findings(game_root, &mut findings);
        collect_launch_target_findings(game_root, runtime_root, &mut findings);
        collect_profile_source_findings(game_root, &mut findings);
        collect_save_findings(game_root, &mut findings);
        let profile = read_active_profile(game_root);
        return Ok(DoctorReport::new(DoctorReportSeed {
                game_root,
                profile,
                activated_profile,
                findings,
                latest_journal,
                last_run,
            }));
    }
    #[cfg(not(feature = "game-doctors"))]
    {
        let mut findings = Vec::new();
        collect_library_findings(game_root, &mut findings);
        collect_winner_findings(game_root, &mut findings);
        collect_step_choice_findings(game_root, &mut findings);
        collect_profile_source_findings(game_root, &mut findings);
        let profile = read_active_profile(game_root);
        return Ok(DoctorReport::new(DoctorReportSeed {
            game_root,
            profile,
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        }));
    }
}

fn collect_external_package_doctor(
    game_root: &Path,
    spec: &crate::capabilities::package_store::DiagnosticsSpec,
) -> DoctorReport
{
    let mut findings = Vec::new();
    for check in &spec.checks
    {
        let path = game_root.join(&check.path);
        let present = if check.directory
        {
            path.is_dir()
        }
        else
        {
            path.is_file()
        };
        let severity = if present
        {
            Severity::Info
        }
        else if check.required
        {
            Severity::Error
        }
        else
        {
            Severity::Warning
        };
        let title = if present
        {
            format!("{} is present", check.label)
        }
        else
        {
            format!("{} is missing", check.label)
        };
        let id = format!("package.{}", check.id);
        FindingDraft::new("package", &id, severity, &title)
        .detail(format!(
            "{} ({})",
            check.path,
            if present { "present" } else { "missing" }
        ))
        .evidence(vec![format!("path: {}", path.display())])
        .push(&mut findings);
    }
    for log in &spec.logs
    {
        let path = game_root.join(&log.path);
        let Ok(text) = fs::read_to_string(&path) else
        {
            continue;
        };
        if !text.to_ascii_lowercase().contains(&log.contains.to_ascii_lowercase())
        {
            continue;
        }
        let severity = match log.severity.as_str()
        {
            "error" => Severity::Error,
            "info" => Severity::Info,
            _ => Severity::Warning,
        };
        let id = format!("package.log.{}", log.id);
        FindingDraft::new("package", &id, severity, &log.label)
            .detail(format!(
                "{} matched `{}`",
                log.path, log.contains
            ))
            .evidence(vec![format!("path: {}", path.display())])
            .push(&mut findings);
    }
    let profile = read_active_profile(game_root);
    return DoctorReport::new(DoctorReportSeed {
        game_root,
        profile,
        activated_profile: None,
        findings,
        latest_journal: None,
        last_run: None,
    });
}

fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

#[cfg(test)]
mod tests;
