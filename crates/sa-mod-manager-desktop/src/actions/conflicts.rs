//! Resolving conflicts between mods: the content index and its badges, per-file winners and patterns, setting patches, preset mixes, external-step providers and load order.

use super::{log_warn, badge_revision, load_badge_cache, collect_overwrite_states, read_game_version_info, BTreeMap, evaluate_mod_game_compat, BadgeCacheFile, unix_now, store_badge_cache, effective_install_roots, IndexedMod, build_content_index, BTreeSet, collect_overwrite_files, refresh_game_version, read_folder_loader_priorities, read_folder_loader_log, collect_script_diagnostics, set_profile_winner, set_profile_ignore_file, ProfileModActivation, set_profile_skip_file, add_profile_patch, AddProfilePatch, explain_target_with_diff, DifferenceDetail, losing_differences_for_mod, patch_template_for_target, merge_patch_document, PatchMerge, key_value_of_line, single_value_patch_document, clear_profile_patches, list_profile_configs, ConfigFilter, diff_profile_preset, PresetProfileDiffRequest, PresetProfileDifference, mix_profile_preset, MixProfilePresetRequest, read_preset_mix_plan, Path, MixProfilePresetPlanRequest, mix_profile_preset_plan, PresetProfileMixPlan, set_step_choice, clear_step_choice, suggest_step_choices, apply_step_suggestions, collect_manual_step_inventory, ManualStepTargetReport, ManualStepTarget, LoadOrderReport, apply_load_order, collect_mod_conflict_summary, pair_winners, prefer_conflict_copy, ConflictPreference};

mod content_index;
mod file_patterns;
mod setting_patches;
mod preset_mix;
mod step_providers;
mod load_order;

pub(crate) use self::content_index::{ContentFocus, ContentScan};
