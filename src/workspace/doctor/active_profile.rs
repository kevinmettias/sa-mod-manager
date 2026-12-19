//! Findings about the active profile's choices: root sources, winner overrides, step choices and the launch target.

use super::{Path, Finding, read_active_profile, state_directory, read_profile_json, read_mod_config_json, effective_install_roots, path_from_package_root, FindingDraft, Severity, profile_variant, profile_launch_executable, game_executable_path_for_launch};

/// Warn when an enabled profile mod's install-root source is missing from disk
/// (deleted library, moved folder). The run would silently skip it; preflight
/// says the same at run time, this surfaces it in the health report.
pub(super) fn collect_profile_source_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile_name = read_active_profile(game_root);
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return;
    };
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            // `optional` marks where a root came from, not whether a run
            // copies it; every enabled root is deployed and must be checked.
            if !root.enabled
            {
                continue;
            }
            let Ok(relative) = path_from_package_root(&root.source) else {
                continue;
            };
            let source = if root.source == "."
            {
                source_root.clone()
            }
            else
            {
                source_root.join(relative)
            };
            if !source.exists()
            {
                FindingDraft::new(
                    "profile",
                    "profile.missing_source",
                    Severity::Warning,
                    &format!(
                        "{}: install root `{}` source is missing",
                        config.id, root.source
                    ),
                )
                .detail(source.display().to_string())
                .fix("Re-import the package or restore its library from trash.")
                .push(findings);
            }
        }
    }
}

/// Report `winners` overrides that stop a destination from being copied (two
/// patterns naming different providers of it), which preflight blocks at run
/// time, and patterns that decide nothing (their mod provides none of the files
/// they match, so those go by load order), which are likely stale or mistyped.
pub(super) fn collect_winner_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let fix = "Clear or correct the winner (`profile-unwinner`, or the Play panel's Per-file winners).";
    if let Ok(problems) = super::super::compat::winner_override_problems(game_root, &profile)
    {
        for (index, problem) in problems.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.{index}"),
                Severity::Error,
                &problem,
            )
            .detail(format!(
                "Per-file winners in profile `{profile}` decide which of a destination's \
                 providers copies it; two patterns naming different providers copy nothing."
            ))
            .fix(fix)
            .push(findings);
        }
    }
    if let Ok(idle) = super::super::compat::idle_winner_rules(game_root, &profile)
    {
        for (index, rule) in idle.into_iter().enumerate()
        {
            FindingDraft::new(
                "winners",
                &format!("winners.idle.{index}"),
                Severity::Warning,
                &rule,
            )
            .detail(format!(
                "A winner decides only among a destination's providers; this pattern in \
                 profile `{profile}` names a mod that provides none of its files."
            ))
            .fix(fix)
            .push(findings);
        }
    }
}

/// Report `step_choices` decisions that no longer match profile content; the
/// decision then does nothing and the shared target silently looks resolved.
pub(super) fn collect_step_choice_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let profile = read_active_profile(game_root);
    let Ok(problems) = super::super::compat::stale_step_choices(game_root, &profile) else {
        return;
    };
    for (index, problem) in problems.into_iter().enumerate()
    {
        FindingDraft::new(
            "step-choices",
            &format!("step_choices.{index}"),
            Severity::Warning,
            &problem,
        )
        .detail(format!(
            "External-tool decisions in profile `{profile}` record which mod's package to apply for a              shared game file; a decision that no longer matches a shared target does nothing."
        ))
        .fix("Re-record it with `step-choice`, or clear it with `step-unchoice`.")
        .push(findings);
    }
}

/// Report a profile whose launch target cannot resolve (unknown variant or a
/// launcher that is not under the install). `prepare-run` refuses these before
/// copying anything; doctor surfaces them before the user tries to play.
pub(super) fn collect_launch_target_findings(
    game_root: &Path,
    runtime_root: &Path,
    findings: &mut Vec<Finding>,
)
{
    if !crate::game::GameContext::resolve(runtime_root).has_resolved_game()
    {
        return;
    }
    let profile = read_active_profile(game_root);
    let (Ok(profile_variant), Ok(profile_launcher)) = (
        profile_variant(game_root, &profile),
        profile_launch_executable(game_root, &profile),
    ) else {
        return;
    };
    let variant = crate::settings::selected_variant()
        .map(str::to_string)
        .or(profile_variant);
    let launcher = crate::settings::selected_launcher()
        .map(str::to_string)
        .or(profile_launcher);
    match game_executable_path_for_launch(runtime_root, variant.as_deref(), launcher.as_deref())
    {
        Ok(Some(_)) => {}
        Ok(None) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target has no executable",
            )
            .detail(format!(
                "variant: {}; launcher: {}",
                variant.as_deref().unwrap_or("(install default)"),
                launcher.as_deref().unwrap_or("(variant default)")
            ))
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
        Err(err) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The profile's launch target cannot be resolved",
            )
            .detail(err.to_string())
            .fix("Set a variant/launcher this install provides (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
    }
}
