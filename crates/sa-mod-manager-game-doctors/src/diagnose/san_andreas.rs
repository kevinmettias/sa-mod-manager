//! The San Andreas doctor: install checks, then what ModLoader's log, config
//! and folders say.

use super::facts::{Facts, flag, items, optional_text, strings, text};
use super::response::Report;
use crate::finding::Finding;
use crate::gta_sa::{
    BaselineDrift, DependencyInput, GtaSaContext, InfrastructureCheck, collect_gta_sa_findings,
};
use sa_mod_manager_modloader_ini::LoaderFacts;
use crate::modloader_ini::{
    ModloaderIniContext, StalePruneInput, collect_modloader_ini_findings,
    collect_modloader_stale_findings,
};
use crate::modloader_log::collect_modloader_log_fields;
use crate::unmanaged_modloader::{
    ModTargetInput, UnmanagedModloaderContext, collect_unmanaged_modloader_findings,
};
use sa_mod_manager_cleo_runtime::{
    CleoDiagnostics, CleoRuntime, CleoScriptIssue, TextKeyConflict,
};
use serde_json::Value;
use std::path::Path;

/// The host mechanism ModLoader's facts come with.
const FOLDER_PRIORITIES: &str = "folder-priorities";
/// The host mechanism CLEO's facts come with.
const SCRIPT_INVENTORY: &str = "script-inventory";

pub(crate) fn diagnose(facts: &Facts<'_>) -> Report
{
    let mut report = Report::of(install_findings(facts));
    if let Some(loader) = facts.runtime_with(FOLDER_PRIORITIES)
    {
        let state = loader.get("folder_priorities").unwrap_or(&Value::Null);
        report.findings.extend(log_findings(state));
        report.activated_profile = config_findings(facts, loader, state, &mut report.findings);
        report.findings.extend(collect_modloader_stale_findings(&StalePruneInput {
            removed_profiles: strings(state, "stale_profiles"),
            reset_active_profile: flag(state, "reset_active_profile"),
        }));
        report.findings.extend(folder_findings(facts, loader, state));
    }
    return report;
}

fn install_findings(facts: &Facts<'_>) -> Vec<Finding>
{
    let inventory = facts
        .runtime_with(SCRIPT_INVENTORY)
        .and_then(|runtime| return runtime.get("script_inventory"))
        .unwrap_or(&Value::Null);
    let cleo_runtime = match text(inventory, "runtime")
    {
        "cleo4" => CleoRuntime::Cleo4,
        "cleo5" => CleoRuntime::Cleo5,
        "present" => CleoRuntime::Present,
        _ => CleoRuntime::Absent,
    };
    let baseline = facts.section("baseline");
    let baseline = baseline.is_object().then(|| {
        return BaselineDrift {
            changed: strings(baseline, "changed"),
            missing: strings(baseline, "missing"),
        };
    });
    let dependencies: Vec<DependencyInput> =
        facts.items("dependencies").iter().map(dependency).collect();
    let infrastructure: Vec<InfrastructureCheck> =
        facts.items("infrastructure").iter().map(infrastructure_check).collect();
    let diagnostics = inventory
        .get("diagnostics")
        .filter(|value| return value.is_object())
        .map(cleo_diagnostics);
    let hint = |names: &[&str]| return facts.hint(names);
    return collect_gta_sa_findings(&GtaSaContext {
        runtime_root: &facts.path("inspected_root"),
        baseline,
        dependencies: &dependencies,
        infrastructure: &infrastructure,
        bootstrap_executable_names: &facts.strings("bootstrap_executables"),
        cleo_runtime,
        cleo_diagnostics: diagnostics.as_ref(),
        provider_hint: &hint,
    });
}

fn dependency(item: &Value) -> DependencyInput
{
    return DependencyInput {
        id: text(item, "id").to_string(),
        name: text(item, "name").to_string(),
        found: flag(item, "found"),
        optional: flag(item, "optional"),
        required_by: strings(item, "required_by"),
        has_source: flag(item, "has_source"),
    };
}

fn infrastructure_check(item: &Value) -> InfrastructureCheck
{
    return InfrastructureCheck {
        label: text(item, "label").to_string(),
        relative: text(item, "relative").to_string(),
        present: flag(item, "present"),
        provider_files: strings(item, "provider_files"),
        requirement: optional_text(item, "requirement").map(str::to_string),
        from_settings: flag(item, "from_settings"),
        missing_severity: optional_text(item, "missing_severity").map(str::to_string),
        missing_title: optional_text(item, "missing_title").map(str::to_string),
    };
}

fn cleo_diagnostics(value: &Value) -> CleoDiagnostics
{
    return CleoDiagnostics {
        blacklisted_plugins: strings(value, "blacklisted_plugins"),
        fxt_conflicts: items(value, "fxt_conflicts")
            .iter()
            .map(|item| {
                return TextKeyConflict {
                    key: text(item, "key").to_string(),
                    files: strings(item, "files"),
                };
            })
            .collect(),
        script_issues: items(value, "script_issues")
            .iter()
            .map(|item| {
                return CleoScriptIssue {
                    script: text(item, "script").to_string(),
                    missing_plugins: strings(item, "missing_plugins"),
                    capabilities: strings(item, "capabilities"),
                };
            })
            .collect(),
    };
}

fn log_findings(state: &Value) -> Vec<Finding>
{
    let Some(log) = state.get("log").filter(|log| return log.is_object()) else
    {
        return Vec::new();
    };
    return collect_modloader_log_fields(
        optional_text(log, "version"),
        &strings(log, "errors"),
        &strings(log, "warnings"),
        flag(log, "truncated"),
    );
}

/// Findings from `modloader.ini`, and the profile it switches on.
fn config_findings(
    facts: &Facts<'_>,
    loader: &Value,
    state: &Value,
    findings: &mut Vec<Finding>,
) -> Option<String>
{
    let config_file = optional_text(loader, "config_file")?;
    let declared = LoaderFacts::of_request(state)?;
    let (raw, active) = collect_modloader_ini_findings(&ModloaderIniContext {
        declared: &declared,
        modloader_folder: Path::new(text(loader, "folder")),
        config_file: Path::new(config_file),
        asi_names: &strings(loader, "library_names"),
        runtime_root: &facts.path("inspected_root"),
        ini_text: optional_text(state, "config_text"),
        manager_profile: facts.text("active_profile"),
        managed_profile: text(state, "managed_profile"),
        is_started_by_manager: flag(state, "started_by_manager"),
    });
    findings.extend(raw);
    return active;
}

fn folder_findings(facts: &Facts<'_>, loader: &Value, state: &Value) -> Vec<Finding>
{
    let mods: Vec<ModTargetInput> = facts
        .items("mods")
        .iter()
        .map(|item| {
            return ModTargetInput {
                id: text(item, "id").to_string(),
                name: optional_text(item, "name").map(str::to_string),
                targets: strings(item, "targets"),
            };
        })
        .collect();
    return collect_unmanaged_modloader_findings(&UnmanagedModloaderContext {
        modloader_folder: Path::new(text(loader, "folder")),
        mods: &mods,
        installed_folders: &strings(state, "installed_folders"),
        active_profile: facts.text("active_profile"),
    });
}
