//! The installed game version and enabled mods that declare it incompatible.

use super::{Path, Finding, read_active_profile, state_directory, read_profile_json, read_mod_config_json};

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
        let input = sa_mod_manager_game_doctors::GameVersionDoctorInput {
            display: &refresh.info.display,
            variant: &refresh.info.variant,
            build_id: refresh.info.build_id,
            evidence: &refresh.info.evidence,
            changed: refresh.changed,
            previous_display: refresh.previous_display.as_deref(),
            incompatible_mods: &[],
        };
        findings.extend(super::map_game_doctor_findings(
            sa_mod_manager_game_doctors::collect_game_version_findings(&input),
        ));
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
        let block =
            evaluation.policy.eq_ignore_ascii_case("block") && evaluation.explicit;
        incompatible.push((config.id, evaluation.reason, evaluation.evidence, block));
    }
    let incompatible_mods: Vec<sa_mod_manager_game_doctors::IncompatibleModInput<'_>> = incompatible
        .iter()
        .map(|(id, reason, evidence, block)| {
            return sa_mod_manager_game_doctors::IncompatibleModInput {
                id,
                reason,
                evidence: evidence.as_deref(),
                block: *block,
            };
        })
        .collect();
    let input = sa_mod_manager_game_doctors::GameVersionDoctorInput {
        display: &refresh.info.display,
        variant: &refresh.info.variant,
        build_id: refresh.info.build_id,
        evidence: &refresh.info.evidence,
        changed: refresh.changed,
        previous_display: refresh.previous_display.as_deref(),
        incompatible_mods: &incompatible_mods,
    };
    findings.extend(super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::collect_game_version_findings(&input),
    ));
}
