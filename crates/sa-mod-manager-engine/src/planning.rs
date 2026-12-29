mod analysis;
mod apply;
mod build;
mod conditional_options;
mod content;
mod copy_journal;
mod deploy_history;
mod graphics_overlay;
mod hash_cache;
mod install_lock;
mod load_order;
mod manual_edit;
mod package_hold;
mod save_names;
pub(crate) use content::RulesOf;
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

pub use analysis::{
    AnalyzeOptions, analyze_package, analyze_package_with_options, detected_option_sources,
};
pub use apply::apply_install_plan_with_overrides;
pub use build::{add_plugin_proposed_operations, build_install_plan, sort_operations_for_apply};
pub use build::{ReadmeCopyInstallRoot, build_install_plan_with_id, readme_copy_install_root};
pub use content::{FolderLoaderConflict, loader_conflicts};
pub use content::{
    ContentCategories, ContentCategory, ContentEntry, ContentIndex, IndexedMod, LoaderFolders,
    LoaderRules, ModContentFlags, ModFile, files_of_mod, files_of_package, entries_of_newcomer, FolderLoaderLogSummary, FolderLoaderPriorities, SectionRows, ViewerRow,
    build_content_index, effective_install_roots, effective_winner, group_entries,
    is_mergeable_game_resource_file, locate_source_for_target, viewer_sections, per_mod_flags,
    read_folder_loader_log, read_folder_loader_priorities, read_folder_loader_config,
    read_folder_loader_priorities_for_profile,
};
#[cfg(any(test, feature = "test-support"))]
pub use content::LoaderProfiles;
pub(crate) use deploy_history::{
    DeployEvidence, applied_runs, latest_deploy_evidence, read_deploy_history, record_deploy_event,
};
pub use copy_journal::{DeploymentExecution, WinnerClaims, is_winner_pattern_match};
pub(crate) use copy_journal::{
    ArchiveEdits, ArchiveReplacement, CopyPolicy, DeployAction, DeploymentLedger, OwedArchiveEdit,
    OwedArchiveEdits, temporary_sibling, destination_is_identical, has_destination_winner_allowance,
    install_root_destination, install_root_relative, is_runtime_layer_file, is_save_file,
    should_skip_file, winner_claims, pattern_identity,
};
pub(crate) use hash_cache::{cached_content_hash, flush_hash_cache};
pub(crate) use plan_dedupe::{option_collision_message, selected_option_collisions};
pub use install_lock::recover_interrupted_install;
pub use install_lock::interrupted_install;
pub(crate) use load_order::{LoadOrderConstraint, solve_load_order};
pub use package_hold::{HeldOperation, hold_packages};
pub use patches::{
    ByteEdit, LinePatch, PatchOperation, apply_byte_patches, apply_line_patches, byte_patches_between, key_value_of_line, parse_profile_patches,
};
pub use profile_deployment::resolve_profile_deployment;
pub use profile_deployment::{
    ProfileContent, ProfileDeployment, deployment_strategy_identity, order_profile, read_ordered_profile,
    resolve_deployment_of, resolve_profile_content,
};
pub use presets::{
    PresetDifference, diff_presets, inspect_preset, mix_preset_plan, mix_presets,
    preset_mix_plan_document, preset_patch_document, read_preset_document, read_preset_mix_plan,
    PresetMixPlanPick,
};
pub use presets::{PresetValueAt, parse_preset, selected_mix_patches};
pub use manual_edit::{GameFileRewrite, rewrite_game_file_journaled};
pub use print::print_install_plan;
pub(crate) use print::print_recovered_manual_steps;
pub use rollback::{
    RollbackOptions, rollback_journal, rollback_journal_with_options, validate_rollback_plugins,
};
pub(crate) use rollback::{is_journal_already_rolled_back, is_run_journal};
pub use run_lock::{RunLock, acquire_run_lock, is_run_in_progress};
pub use run::{
    materialize_profile_for_run_preflighted_with_force, recover_abandoned_runs, prepare_run,
    PrepareRunOptions, PrepareRunReport, validate_deployment_plan,
};
pub use run::{
    add_folder_loader_profile_argument, is_mod_config_deployable, mod_folders_of, render_profile_patch,
    render_profile_loader_config, FolderLoaderRender,
};
pub use run_outcome::{
    RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RUN_RESULT_SUCCESS, RunOutcome,
    read_run_outcome_for_journal, txid_from_journal, write_run_outcome,
};
