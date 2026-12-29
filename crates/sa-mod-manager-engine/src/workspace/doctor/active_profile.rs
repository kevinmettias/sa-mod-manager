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
                    &format!("Files of {} are missing: {}", config.id, root.source),
                )
                .detail(format!("This profile copies from {}, which is not there.", source.display()))
                .fix("Import the mod again, or bring its files back: \"Trash\" on the Health page, or `trash list`.")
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
    let fix = "Clear or correct the rule: \"Files with a fixed winner\" on the Play page, or `profile-unwinner`.";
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
                "The per-file winners of the profile {profile} say which mod provides a file that several \
                 mods bring. Where two rules name different mods, neither is copied."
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
                "This rule of the profile {profile} names a mod that has none of the files it is about, \
                 so it does nothing."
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
            "The profile {profile} records whose change is made to a game file that several mods change. This choice fits no such file any more, so it does nothing."
        ))
        .fix("Choose again with `step-choice`, or clear the choice with `step-unchoice`.")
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
                "The program that this profile starts is not there",
            )
            .detail(format!(
                "Variant of the game: {}. Launcher: {}.",
                variant.as_deref().unwrap_or("as installed"),
                launcher.as_deref().unwrap_or("the one of the variant")
            ))
            .fix("Choose a variant and a launcher that this game folder has (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
        Err(err) => {
            FindingDraft::new(
                "launch",
                "launch.target",
                Severity::Error,
                "The program that this profile starts could not be found",
            )
            .detail(err.to_string())
            .fix("Choose a variant and a launcher that this game folder has (`profile-variant`, `profile-launcher`).")
            .push(findings);
        }
    }
}
