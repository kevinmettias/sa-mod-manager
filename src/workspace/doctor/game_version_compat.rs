//! The installed game version and enabled mods that declare it incompatible.

use super::{Path, Finding, Severity, read_active_profile, state_directory, read_profile_json, read_mod_config_json};

/// The installed game version and any enabled mod that explicitly declares it
/// unsupported. A heuristic/unconfirmed range warns; an explicit `block` range
/// is an error, matching preflight.
pub(super) fn collect_game_compat_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Ok(refresh) = super::super::game_compat::refresh_game_version(game_root) else {
        return;
    };
    let mut detail = format!("{} ({})", refresh.info.display, refresh.info.variant);
    if let Some(build) = refresh.info.build_id
    {
        detail.push_str(&format!("; steam build {build}"));
    }
    findings.push(Finding {
        id: "game-version".to_string(),
        severity: Severity::Info,
        category: "runtime".to_string(),
        title: "Installed game version".to_string(),
        detail,
        evidence: refresh.info.evidence.clone(),
        suppressed: false,
        suggested_fix: None,
    });
    if refresh.changed
    {
        findings.push(Finding {
            id: "game-version-changed".to_string(),
            severity: Severity::Warning,
            category: "compatibility".to_string(),
            title: "The game version changed since it was last recorded".to_string(),
            detail: format!(
                "{} -> {}; re-check mod compatibility",
                refresh
                    .previous_display
                    .clone()
                    .unwrap_or_else(|| "(unknown)".to_string()),
                refresh.info.display
            ),
            evidence: refresh.info.evidence.clone(),
            suppressed: false,
            suggested_fix: Some(
                "run `game version` and review `mod compat <id> --check`".to_string(),
            ),
        });
    }
    let profile_name = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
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
        findings.push(Finding {
            id: "mod-game-compat".to_string(),
            severity: if block
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            },
            category: "compatibility".to_string(),
            title: format!(
                "{} is incompatible with the installed game",
                config.id
            ),
            detail: evaluation.reason.clone(),
            evidence: evaluation
                .evidence
                .clone()
                .map(|evidence| vec![evidence])
                .unwrap_or_default(),
            suppressed: false,
            suggested_fix: Some(format!(
                "run `mod compat {} --check`, then override or disable the mod",
                config.id
            )),
        });
    }
}
