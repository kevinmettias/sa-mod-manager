use crate::prelude::*;

mod profile_pass;
mod mod_eligibility;
mod install_roots;
mod load_order_rules;
mod content_hazards;
mod external_tool_steps;
mod online_policy;
mod readme_conflicts;
mod deployable_content;
mod runtime_requirements;
mod duplicate_plugins;
mod game_folder_mods;

pub use self::profile_pass::preflight_profile_verified;
use self::mod_eligibility::{has_review_requirement, is_another_enabled_mod_match, push_version_finding};
use self::install_roots::{InstallRootCheck, UnreadPluginFolder, check_install_roots};
use self::load_order_rules::push_broken_order_rules;
use self::content_hazards::push_content_hazards;
use self::external_tool_steps::{push_shared_step_warning, push_stale_step_choice_warning};
use self::online_policy::push_online_policy_warning;
use self::readme_conflicts::push_readme_conflict_warnings;
use self::deployable_content::{
    is_payload_inside_unselected_option, manual_step_alternative_note, push_manual_only_warning, push_no_content_warning,
};
use self::runtime_requirements::push_missing_runtime_warnings;
use self::duplicate_plugins::push_duplicate_plugin_warnings;
pub(super) use self::duplicate_plugins::plugins_to_load;
use self::game_folder_mods::{push_applied_run_warning, push_disabled_in_place_warning};

/// How many sample entries a preflight finding lists.
const EVIDENCE_LIMIT: usize = 3;
const PROBLEM_SAMPLE_LIMIT: usize = 2;

/// The result of checking a profile before any mutation. Blockers stop the
/// action unless `--force`; with force they become recorded overrides.
#[derive(Clone, Debug, Default)]
pub struct PreflightOutcome
{
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
    pub overrides: Vec<String>,
}

impl PreflightOutcome
{
    pub fn is_blocked(&self) -> bool
    {
        return !self.blockers.is_empty();
    }

    pub fn blocker_message(&self) -> String
    {
        return format!(
            "profile preflight failed; rerun with --force to override:\n  {}",
            self.blockers.join("\n  ")
        );
    }
}

pub fn preflight_profile(
    game_root: &Path,
    profile_name: &str,
    force: ForceMode,
) -> Result<PreflightOutcome, AppError>
{
    let _packages = crate::planning::hold_packages();
    return preflight_profile_verified(game_root, profile_name, force, HashDepth::Quick);
}

#[cfg(test)]
mod tests;
