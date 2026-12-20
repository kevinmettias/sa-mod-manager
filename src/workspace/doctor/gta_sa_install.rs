//! GTA San Andreas install checks: package- and manager-resolved inputs feed
//! the extracted game-doctor crate and its findings are appended to the report.

use super::*;
use sa_mod_manager_game_doctors::{
    BaselineDrift, DependencyInput, GtaSaContext, InfrastructureCheck, collect_gta_sa_findings,
};

pub(super) fn collect_gta_sa_install_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let context = crate::game::GameContext::resolve(runtime_root);
    let bootstrap_executable_names = context.bootstrap_executable_names();
    let infrastructure: Vec<InfrastructureCheck> = inspect_infrastructure(runtime_root)
        .into_iter()
        .map(|item| {
            return InfrastructureCheck {
                label: item.label,
                relative: item.relative,
                present: item.present,
                provider_files: item.provider_files,
                requirement: item.requirement,
                from_settings: item.from_settings,
                missing_severity: item.missing_severity,
                missing_title: item.missing_title,
            };
        })
        .collect();
    let baseline = match super::super::baseline::diff_baseline(game_root)
    {
        Ok(Some(diff)) if !diff.is_clean() =>
        {
            Some(BaselineDrift {
                changed: diff.changed,
                missing: diff.missing,
            })
        }
        _ => None,
    };
    let dependencies: Vec<DependencyInput> = super::super::dependencies::collect_dependency_status(runtime_root)
        .into_iter()
        .map(|status| {
            return DependencyInput {
                id: status.id,
                name: status.name,
                found: status.found,
                optional: status.optional,
                required_by: status.required_by,
                has_source: status.has_source,
            };
        })
        .collect();
    let cleo_runtime = detect_cleo_runtime(runtime_root);
    let cleo_diagnostics = (cleo_runtime != CleoRuntime::Absent)
        .then(|| collect_cleo_diagnostics(runtime_root));
    let provider_hint =
        |names: &[&str]| super::imported_provider_hint(game_root, names);
    let sa_context = GtaSaContext {
        game_root,
        runtime_root,
        baseline,
        dependencies: &dependencies,
        infrastructure: &infrastructure,
        bootstrap_executable_names: &bootstrap_executable_names,
        cleo_runtime,
        cleo_diagnostics: cleo_diagnostics.as_ref(),
        provider_hint: &provider_hint,
    };
    findings.extend(super::map_game_doctor_findings(collect_gta_sa_findings(&sa_context)));
}
