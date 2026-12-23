//! GTA San Andreas install checks: package- and manager-resolved inputs feed
//! the package-declared game-doctor plugin.

use super::*;

pub(super) fn collect_gta_sa_install_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    let context = crate::game::GameContext::resolve(runtime_root);
    let bootstrap_executable_names = context.bootstrap_executable_names();
    let infrastructure_items = inspect_infrastructure(runtime_root);
    let mut extra_sets: Vec<Vec<String>> = Vec::new();
    let infrastructure: Vec<serde_json::Value> = infrastructure_items
        .iter()
        .map(|item| {
            let mut wanted = vec![item.relative.clone()];
            wanted.extend(item.provider_files.iter().cloned());
            extra_sets.push(wanted);
            return serde_json::json!({
                "label": item.label,
                "relative": item.relative,
                "present": item.present,
                "provider_files": item.provider_files,
                "requirement": item.requirement,
                "from_settings": item.from_settings,
                "missing_severity": item.missing_severity,
                "missing_title": item.missing_title,
            });
        })
        .collect();
    let baseline = match super::super::baseline::diff_baseline(game_root)
    {
        Ok(Some(diff)) if !diff.is_clean() =>
        {
            Some(serde_json::json!({
                "changed": diff.changed,
                "missing": diff.missing,
            }))
        }
        _ => None,
    };
    let dependencies: Vec<serde_json::Value> = super::super::dependencies::collect_dependency_status(runtime_root)
        .into_iter()
        .map(|status| {
            return serde_json::json!({
                "id": status.id,
                "name": status.name,
                "found": status.found,
                "optional": status.optional,
                "required_by": status.required_by,
                "has_source": status.has_source,
            });
        })
        .collect();
    let cleo_runtime = detect_cleo_runtime(runtime_root);
    let cleo_runtime_id = match cleo_runtime
    {
        CleoRuntime::Absent => "absent",
        CleoRuntime::Present => "present",
        CleoRuntime::Cleo4 => "cleo4", // domain-vocabulary: allow: game-doctors plugin action id
        CleoRuntime::Cleo5 => "cleo5", // domain-vocabulary: allow: game-doctors plugin action id
    };
    let cleo_diagnostics = (cleo_runtime != CleoRuntime::Absent)
        .then(|| collect_cleo_diagnostics(runtime_root));
    let root = super::plugin_root(&[game_root, runtime_root]);
    let payload = serde_json::json!({
        "root": super::slash_path(&root),
        "game_root": super::slash_path(game_root),
        "runtime_root": super::slash_path(runtime_root),
        "baseline": baseline,
        "dependencies": dependencies,
        "infrastructure": infrastructure,
        "bootstrap_executable_names": bootstrap_executable_names,
        "cleo_runtime": cleo_runtime_id, // domain-vocabulary: allow: game-doctors plugin payload key
        "cleo_diagnostics": cleo_diagnostics, // domain-vocabulary: allow: game-doctors plugin payload key
        "hints": super::provider_hints_for(game_root, &extra_sets),
    });
    let response = super::invoke_game_doctors("gta_sa", &root, payload).unwrap_or(serde_json::Value::Null); // domain-vocabulary: allow: game-doctors plugin action id
    findings.extend(super::map_game_doctor_wire_findings(&response));
}
