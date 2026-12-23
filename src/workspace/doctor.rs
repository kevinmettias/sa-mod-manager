use crate::prelude::*;

mod report;
mod finding_draft;
mod environment_profile;
mod saves;
mod manager_records;
mod game_version_compat;
mod runtime_layer;
mod steam_and_special_k;
mod script_hook_log;
mod library;
mod active_profile;
mod gta_sa_install;
mod unmanaged_modloader_folders;
mod modloader_ini;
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
use self::library::collect_library_findings;
use self::active_profile::{
    collect_profile_source_findings,
    collect_winner_findings,
    collect_step_choice_findings,
    collect_launch_target_findings,
};
use self::gta_sa_install::collect_gta_sa_install_findings;
use self::unmanaged_modloader_folders::collect_unmanaged_modloader_findings;
use self::modloader_ini::{collect_modloader_stale_findings, collect_modloader_ini_findings};
use self::modloader_log::collect_modloader_log_findings;
pub(crate) use self::last_run::print_last_run;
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

/// Mapping from package-plugin doctor findings onto the manager's report type.
#[derive(serde::Deserialize)]
struct DoctorFindingWire
{
    id: String,
    severity: String,
    category: String,
    title: String,
    detail: String,
    #[serde(default)]
    evidence: Vec<String>,
    #[serde(default)]
    suppressed: bool,
    #[serde(default)]
    suggested_fix: Option<String>,
}

pub(super) fn map_game_doctor_wire_findings(value: &serde_json::Value) -> Vec<Finding>
{
    let raw: Vec<DoctorFindingWire> = serde_json::from_value(
        value.get("findings").cloned().unwrap_or_default(),
    )
    .unwrap_or_default();
    return raw
        .into_iter()
        .map(|finding| {
            let severity = match finding.severity.as_str()
            {
                "warning" => Severity::Warning,
                "error" => Severity::Error,
                _ => Severity::Info,
            };
            return Finding {
                id: finding.id,
                severity,
                category: finding.category,
                title: finding.title,
                detail: finding.detail,
                evidence: finding.evidence,
                suppressed: finding.suppressed,
                suggested_fix: finding.suggested_fix,
            };
        })
        .collect();
}

pub(super) fn slash_path(path: &Path) -> String
{
    return path.to_string_lossy().replace('\\', "/");
}

pub(super) fn plugin_root(paths: &[&Path]) -> PathBuf
{
    let mut parents: Vec<PathBuf> = paths
        .iter()
        .map(|path| return path.parent().map(Path::to_path_buf).unwrap_or_else(|| return path.to_path_buf()))
        .collect();
    let Some(first) = parents.first().cloned() else
    {
        return PathBuf::from(".");
    };
    let mut root = first;
    for parent in &parents
    {
        while !parent.starts_with(&root)
        {
            let Some(next) = root.parent() else
            {
                return PathBuf::from(".");
            };
            if next == root
            {
                return PathBuf::from(".");
            }
            root = next.to_path_buf();
        }
    }
    return root;
}

pub(super) fn invoke_game_doctors(
    action: &str,
    install_root: &Path,
    mut payload: serde_json::Value,
) -> Result<serde_json::Value, AppError>
{
    let Some(plugin) = crate::capabilities::global_plugin_for_operation(
        crate::capabilities::PluginOperation::GameDoctors.id(),
    )?
    else
    {
        return Err(AppError::Usage(
            "no loaded package enables the game doctors plugin".to_string(),
        ));
    };
    if let Some(object) = payload.as_object_mut()
    {
        object.insert(
            "action".to_string(),
            serde_json::Value::String(action.to_string()),
        );
    }
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        &plugin,
        install_root,
        crate::capabilities::PluginOperation::GameDoctors.id(),
        &payload,
    )?;
    if let Some(error) = response.get("error").and_then(serde_json::Value::as_str)
    {
        return Err(AppError::Usage(error.to_string()));
    }
    return Ok(response);
}

pub(super) fn doctor_findings(
    action: &str,
    install_root: &Path,
    payload: serde_json::Value,
) -> Vec<Finding>
{
    let Ok(response) = invoke_game_doctors(action, install_root, payload) else
    {
        return Vec::new();
    };
    return map_game_doctor_wire_findings(&response);
}

pub(super) fn provider_hints_for(
    game_root: &Path,
    extra_sets: &[Vec<String>],
) -> serde_json::Value
{
    let mut map = serde_json::Map::new();
    let mut sets: Vec<Vec<String>> = Vec::new();
    if let Ok(response) = invoke_game_doctors("provider_sets", Path::new("."), serde_json::json!({}))
    {
        for set in response
            .get("sets")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            let names: Vec<String> = set
                .as_array()
                .map(|items| return items.iter().filter_map(serde_json::Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            if !names.is_empty()
            {
                sets.push(names);
            }
        }
    }
    sets.extend(extra_sets.iter().map(|set| return set.to_vec()));
    for names in sets
    {
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        if let Some(hint) = imported_provider_hint(game_root, &refs)
        {
            map.insert(names.join("|"), serde_json::Value::String(hint));
        }
    }
    return serde_json::Value::Object(map);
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
    {
        if let Some(install) = context.install.as_ref()
            && let Some(profile) = context.doctor_profile()
            && let Some(report) =
                collect_compiled_doctor_report(game_root, install, profile.id())
        {
            return Ok(report);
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
        collect_gta_sa_install_findings(game_root, runtime_root, &mut findings);
        collect_modloader_log_findings(runtime_root, &mut findings);
        let activated_profile = collect_modloader_ini_findings(game_root, runtime_root, &mut findings);
        let run = collect_run_findings(game_root, &mut findings);
        let latest_journal = run.latest_journal;
        let last_run = run.last_run;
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
}

/// Run the compiled game-doctor collector a package doctor profile names, then
/// the shared host collectors every compiled game report includes.
fn collect_compiled_doctor_report(
    game_root: &Path,
    install: &GameInstall,
    profile_id: &str,
) -> Option<DoctorReport>
{
    let episodes: Vec<String> = install
        .variants
        .iter()
        .flat_map(|variant| return variant.episodes.iter().cloned())
        .collect();
    let variant_executables: Vec<String> = install
        .variants
        .iter()
        .flat_map(|variant| return variant.executables.iter().cloned())
        .collect();
    let runtime_logs = self::script_hook_log::runtime_log_names(game_root);
    let adopt_spec = crate::game::GameContext::resolve(game_root).compiled_adopt_spec();
    let empty_names: Vec<String> = Vec::new();
    let (runtime_patch_names, runtime_patch_prefixes) = match &adopt_spec
    {
        Some(spec) =>
        {
            (spec.runtime_patch_names.clone(), spec.runtime_patch_prefixes.clone())
        }
        None => (empty_names.clone(), empty_names),
    };
    let install_root = Path::new(&install.root);
    let root = self::plugin_root(&[game_root, install_root]);
    let response = self::invoke_game_doctors(
        "compiled",
        &root,
        serde_json::json!({
            "root": self::slash_path(&root),
            "profile_id": profile_id,
            "game_root": self::slash_path(game_root),
            "install_root": self::slash_path(install_root),
            "episodes": episodes,
            "variant_executables": variant_executables,
            "runtime_logs": runtime_logs,
            "runtime_patch_names": runtime_patch_names,
            "runtime_patch_prefixes": runtime_patch_prefixes,
            "max_log_tail_bytes": MAX_LOG_TAIL_BYTES,
            "max_control_file_bytes": MAX_CONTROL_FILE_BYTES,
            "hints": self::provider_hints_for(game_root, &[]),
        }),
    )
    .ok()?;
    if response.get("findings").is_none_or(serde_json::Value::is_null)
    {
        return None;
    }
    let mut findings = self::map_game_doctor_wire_findings(&response);
    collect_library_findings(game_root, &mut findings);
    collect_winner_findings(game_root, &mut findings);
    collect_step_choice_findings(game_root, &mut findings);
    collect_launch_target_findings(game_root, game_root, &mut findings);
    let run = collect_run_findings(game_root, &mut findings);
    let latest_journal = run.latest_journal;
    let last_run = run.last_run;
    collect_profile_source_findings(game_root, &mut findings);
    collect_save_findings(game_root, &mut findings);
    return Some(DoctorReport::new(DoctorReportSeed {
        game_root,
        profile: read_active_profile(game_root),
        activated_profile: None,
        findings,
        latest_journal,
        last_run,
    }));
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
        let severity = log.severity;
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
