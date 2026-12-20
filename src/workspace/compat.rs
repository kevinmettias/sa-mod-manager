use crate::prelude::*;

mod catalog_rules;
mod file_conflicts;
mod manual_steps;
mod content_hazards;
mod explain;
mod profile_content;
mod modloader_ignore_files;
mod modloader_folder_conflicts;

pub(crate) use self::catalog_rules::{CompatFinding, check_profile_compat, apply_compat_fixes, is_id_match};
pub(crate) use self::file_conflicts::{ProviderDifference, ProfileConflict, group_conflicts_by_asset_family, profile_winner_map, pick_effective_winner, ShadowedMod, collect_profile_conflicts, collect_profile_conflict_report, protected_target_kind, protected_target_kind_for_context, is_documentation_target, file_conflict_warnings, conflict_plugin_warnings, collect_mod_conflict_summary, ModConflictReport, ConflictDifferenceReport, collect_conflict_differences, idle_winner_rules, winner_override_problems, losing_differences_for_mod, patch_template_for_target, single_value_patch_document, is_config_conflict_target, ConflictPreference, prefer_conflict_copy};
use self::file_conflicts::{is_false_flag, provider_differences};
pub(crate) use self::manual_steps::{BootstrapCollision, collect_bootstrap_collisions, collect_manual_step_collisions, ManualStepTarget, ManualStepTargetReport, CrossKindCollision, collect_cross_kind_collisions, collect_manual_step_targets, collect_manual_step_inventory, set_step_choice, clear_step_choice, StepSuggestion, StepSuggestionReport, suggest_step_choices, apply_step_suggestions, stale_step_choices};
pub(crate) use self::content_hazards::collect_spec_warnings;
#[cfg(test)]
pub(crate) use self::content_hazards::{collect_saints_row_warnings, collect_gta_v_warnings, collect_gta_iv_warnings};
pub(crate) use self::explain::{Explanation, DifferenceDetail, explain_target_with_diff};
pub(crate) use self::profile_content::{is_deployed_by_run, profile_run_targets};
use self::profile_content::{profile_ids, indexed_mods};
use self::modloader_ignore_files::{has_profile_file_ignore, profile_ignore_entries};
pub(crate) use self::modloader_folder_conflicts::collect_profile_modloader_conflicts;
#[cfg(test)]
pub(crate) use self::catalog_rules::CompatFix;
#[cfg(test)]
use self::catalog_rules::{check_profile_compat_with, requires_finding, is_rule_match};
#[cfg(test)]
use self::file_conflicts::{shadowed_mods, summarize_conflict_pairs, summarize_step_suggestions, summarize_conflicts, is_all_copies_identical};
#[cfg(test)]
use self::manual_steps::{bootstrap_collisions_from, manual_step_collisions_from, apply_bootstrap_choices, cross_kind_collisions_from, apply_cross_kind_choices, SingleProviderFilter, manual_step_targets_from, apply_step_choices};
#[cfg(test)]
use self::content_hazards::layered_overlay_conflicts;
#[cfg(test)]
pub(crate) use self::explain::ExplainedTarget;
#[cfg(test)]
use self::explain::is_target_query_match;

/// A file is only a conflict when at least two providers claim it.
const MIN_PROVIDERS_FOR_CONFLICT: usize = 2;

#[cfg(test)]
mod tests;
