//! The installed game version and enabled mods that declare it incompatible.

use super::{Path, Finding, read_active_profile, state_directory, read_profile_json, read_mod_config_json};

fn version_findings(
    refresh: &super::super::game_compat::GameVersionRefresh,
    incompatible: &[(String, String, Option<String>, bool)],
) -> Vec<Finding>
{
    let mods: Vec<serde_json::Value> = incompatible
        .iter()
        .map(|(id, reason, evidence, block)| {
            return serde_json::json!({
                "id": id,
                "reason": reason,
                "evidence": evidence,
                "block": block,
            });
        })
        .collect();
    let response = super::invoke_game_doctors(
        "game_version",
        Path::new("."),
        serde_json::json!({
            "display": refresh.info.display,
            "variant": refresh.info.variant,
            "build_id": refresh.info.build_id,
            "evidence": refresh.info.evidence,
            "changed": refresh.changed,
            "previous_display": refresh.previous_display,
            "incompatible_mods": mods,
        }),
    )
    .unwrap_or(serde_json::Value::Null);
    return super::map_game_doctor_wire_findings(&response);
}

/// The installed game version and any enabled mod that explicitly declares it
/// unsupported. A heuristic/unconfirmed range warns; an explicit `block` range
/// is an error, matching preflight.
pub(super) fn collect_game_compat_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(refresh) = super::super::game_compat::refresh_game_version(game_root) else {
        return;
    };
    let profile_name = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        findings.extend(version_findings(&refresh, &[]));
        return;
    };
    let mut incompatible: Vec<(String, String, Option<String>, bool)> = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let evaluation =
            super::super::game_compat::evaluate_mod_game_compat(&config, &refresh.info);
        if evaluation.status
            != super::super::game_compat::GameCompatStatus::ExplicitIncompatible
        {
            continue;
        }
        let block = evaluation.policy == crate::model::GameCompatMode::Block && evaluation.explicit;
        incompatible.push((config.id, evaluation.reason, evaluation.evidence, block));
    }
    findings.extend(version_findings(&refresh, &incompatible));
}
