mod analysis;
mod apply;
mod build;
mod conditional_options;
mod content;

pub(crate) use self::content::invoke_modloader_ini;
mod copy_journal;
mod deploy_history;
mod graphics_overlay;
mod hash_cache;
mod install_lock;
mod load_order;
mod manual_edit;
mod package_hold;
mod save_names;
mod modloader_rules;
pub(crate) use modloader_rules::ModLoaderLoadRules;
mod patches;
mod plan_dedupe;
mod presets;
mod profile_deployment;
mod readme_prose;
pub(crate) use readme_prose::external_download_url;
mod print;
mod rollback;
mod run;
mod run_lock;
mod run_outcome;
mod transaction_claim;

pub(crate) use analysis::{
    AnalyzeOptions, analyze_package, analyze_package_with_options, detected_option_sources,
};
pub(crate) use apply::apply_install_plan_with_overrides;
#[cfg(test)]
pub(crate) use build::PACKAGE_GTA3_IMG_TARGET;
pub(crate) use build::{
    ReadmeCopyInstallRoot, add_plugin_proposed_operations, build_install_plan,
    build_install_plan_with_id, readme_copy_install_root, sort_operations_for_apply,
};
pub(crate) use content::{
    ContentCategories, ContentCategory, ContentEntry, ContentIndex, IndexedMod, LoaderFolders, ModContentFlags, ModLoaderConflict, ModLoaderLogSummary,
    ModLoaderPriorities, SectionRows, ViewerRow, build_content_index, effective_install_roots,
    effective_winner, group_entries, is_mergeable_game_resource_file, locate_source_for_target, viewer_sections,
    modloader_active_profile, modloader_conflicts, modloader_managed_parent, modloader_managed_profile_name,
    per_mod_flags,
    parse_modloader_priorities_for, read_modloader_log, read_modloader_priorities,
    read_modloader_ini, read_modloader_priorities_for_profile,
};
pub(crate) use deploy_history::{
    DeployEvidence, applied_runs, latest_deploy_evidence, read_deploy_history, record_deploy_event,
};
pub(crate) use copy_journal::{
    ArchiveEdits, ArchiveReplacement, CopyPolicy, DeployAction, DeploymentExecution, DeploymentLedger, OwedArchiveEdit,
    OwedArchiveEdits, WinnerClaims, temporary_sibling, destination_is_identical, has_destination_winner_allowance, install_root_destination,
    install_root_relative, is_runtime_layer_file, is_save_file, should_skip_file, winner_claims,
    is_winner_pattern_match, pattern_identity,
};
pub(crate) use hash_cache::{cached_content_hash, flush_hash_cache};
pub(crate) use plan_dedupe::{option_collision_message, selected_option_collisions};
pub(crate) use install_lock::{interrupted_install, recover_interrupted_install};
pub(crate) use load_order::{LoadOrderConstraint, solve_load_order};
pub(crate) use package_hold::{HeldOperation, hold_packages};
pub(crate) use patches::{LinePatch, apply_line_patches, key_value_of_line, parse_profile_patches};
pub(crate) use profile_deployment::{
    ProfileContent, ProfileDeployment, deployment_strategy_identity, order_profile, read_ordered_profile,
    resolve_deployment_of, resolve_profile_content, resolve_profile_deployment,
};
pub(crate) use presets::{
    PresetDifference, PresetValueAt, diff_presets, inspect_preset,
    mix_preset_plan, mix_presets, parse_preset, preset_mix_plan_document,
    preset_patch_document, read_preset_document, read_preset_mix_plan, PresetMixPlanPick,
    selected_mix_patches,
};
pub(crate) use manual_edit::{GameFileRewrite, rewrite_game_file_journaled};
pub(crate) use print::{print_install_plan, print_recovered_manual_steps};
pub(crate) use rollback::{
    RollbackOptions, is_journal_already_rolled_back, is_run_journal, rollback_journal,
    rollback_journal_with_options, validate_rollback_plugins,
};
pub(crate) use run_lock::{RunLock, acquire_run_lock};
pub(crate) use run::{
    add_modloader_profile_argument, materialize_profile_for_run_preflighted_with_force, recover_abandoned_runs,
    is_mod_config_deployable, modloader_folders_of, prepare_run,
    render_profile_patch,
    render_profile_modloader_ini, ModloaderRender, PrepareRunOptions, PrepareRunReport,
    validate_deployment_plan,
};
pub(crate) use run_outcome::{
    RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RUN_RESULT_SUCCESS, RunOutcome,
    read_run_outcome_for_journal, txid_from_journal, write_run_outcome,
};
