mod adopt;
mod archive_contents;
mod archive_format;
mod artifact_inspect;
mod baseline;
pub mod byte_files;
pub mod byte_tools;
pub mod code_names;
pub mod file_templates;
mod free_memory;
pub mod game_memory;
mod bootstrap;
mod bootstrap_install;
mod bootstrap_plan;
mod compat;
mod completion_gate;
mod compose;
mod content_identity;
mod cow;
mod crash_history;
mod credentials;
mod deployment;
mod declared_dependencies;
mod declared_preflight;
mod dependencies;
mod badge_cache;
mod display_fetch;
mod display_meta;
mod thumbnail;
mod vortex;
mod replay;
mod emulator;
mod dev_link;
mod doctor;
mod engine_inspect;
mod experiment;
mod foreign;
mod preset_profile;
mod executables;
mod external_order;
mod game;
mod game_compat;
pub mod game_standings;
mod game_version;
mod gc;
mod downloaded_packages;
mod import;
mod known_folder;
mod infrastructure;
mod instances;
mod integrity;
mod inputs_revision;
mod live_package;
mod load_order;
mod load_order_export;
mod membership;
mod manual_steps;
mod mod_config;
mod mod_inspect;
mod mod_meta;
mod mod_remove;
mod folder_loader_cleanup;
mod loader_priority;
mod tool_package;
mod online_policy;
mod option_select;
mod other_installs;
mod overwrite;
mod overwrite_state;
mod package_repair;
mod operation;
mod update_apply;
mod update_check;
mod update_config;
mod update_detect;
mod update_gc;
mod update_history;
mod capture_bridge;
mod content_store;
mod transaction;
mod update_provider;
mod vfs_engine;
mod vfs_plan;
mod vfs_provider;
mod package_browse;
pub mod package_library;
pub mod package_problems;
mod preflight;
mod profile_bundle;
mod profile_patch;
mod profile_rules;
mod profiles;
mod provenance;
pub(crate) mod readme_scan;
mod review_queue;
mod rules;
mod plugin_libraries;
mod run_plan;
mod runtime_bridge;
mod save_facts;
mod save_inspect;
mod plugin_saves;
mod save_session;
mod save_sets;
pub mod save_editing;
pub mod save_write;
mod snapshot_age;
mod saves;
mod saves_reconstruction;
mod scan;
mod separators;
mod profile_diff;
mod special_k;
mod special_k_local;
mod state;
mod state_report;
mod steam;
mod steam_intercept;
pub mod steam_play;
mod state_backup;
mod storefront;
mod support_bundle;
mod trash;
mod wrap;

pub use sa_mod_manager_foundation::at_once::each_of;
pub use adopt::{ProfileMerge, apply_adopt, collect_adopt_report};
pub use adopt::{AdoptApply, AdoptReport};
pub(crate) use archive_format::{ArchiveEdit, write_edited_archive};
pub use archive_contents::{
    extract_archive_entry, inspect_archive, remove_archive_entry, replace_archive_entry, verify_archive,
};
pub use artifact_inspect::inspect_artifact;
pub use replay::{read_replay_trace, replay_report, simulate_replay, write_replay_jsonl};
pub use emulator::{
    EmulatorProfile, detect_emulators, launch_emulator_state,
    read_emulator_profiles, register_emulator,
};
pub use profile_patch::{
    AddProfilePatch, PatchMerge, PatchPreview, add_profile_patch, add_profile_patch_operations, clear_profile_patches,
    export_profile_patches, import_profile_patches, list_profile_patches, preview_profile_patch,
};
pub use profile_patch::merge_patch_document;
pub use external_order::{
    ExternalOrderFormat, ImportOrderOptions, export_profile_order, import_profile_order,
};
pub use profile_rules::{RuleClear, update_profile_order_rules};
pub use load_order::{ConstraintReport, OrderedMod, apply_load_order, import_loot_order, plan_load_order};
pub use load_order::{LoadOrderReport, MatchableMod, match_mods, matchable_for};
pub use load_order_export::export_loot_userlist;
pub use baseline::{create_baseline, diff_baseline};
pub use baseline::BaselineDiff;
pub use bootstrap::{collect_bootstrap_report, learn_bootstrap_baseline};
pub use bootstrap::BootstrapReport;
pub use bootstrap_plan::collect_bootstrap_plan;
pub use review_queue::collect_review_queue;
pub use bootstrap_install::{
    BootstrapInstallReport, BootstrapInstallStatus, collect_bootstrap_installs, install_bootstrap, uninstall_bootstrap,
};
pub use dev_link::{
    DevLinkRequest, collect_local_packages, link_dev_folder,
    refresh_local_package, unlink_dev_package,
};
pub use foreign::{
    ForeignActivationReport, ForeignStateDiff, activate_profile_from_foreign, diff_foreign_state,
    read_installed_ini, scan_foreign_archives,
};
pub use preset_profile::{
    MixProfilePresetPlanRequest, MixProfilePresetRequest, PresetProfileDiffRequest, PresetProfileMixPlan,
    diff_profile_preset, mix_profile_preset, mix_profile_preset_plan,
};
pub use preset_profile::PresetProfileDifference;
pub use compose::{
    AssetFilter, ComposeOptions, ComposePick, ConfigFilter, compose_package, compose_plan_document,
    list_profile_assets, list_profile_configs, read_compose_plan,
};
pub use compose::{ProfileConfig, compose_command_line};
pub use completion_gate::{collect_completion_gate, render_completion_gate_markdown};
pub use completion_gate::CompletionGateReport;
pub use compat::{
    apply_compat_fixes, check_profile_compat, collect_conflict_differences, has_compat_rules, waiting_compat_fixes,
    group_conflicts_by_asset_family, collect_cross_kind_collisions, collect_manual_step_collisions,
    collect_manual_step_inventory, collect_bootstrap_collisions, BootstrapCollision,
    collect_manual_step_targets, collect_profile_conflicts, collect_profile_folder_loader_conflicts,
    collect_mod_conflict_summary, CrossKindCollision, ModConflictReport, prefer_conflict_copy,
    pair_winners, ConflictPreference, clear_step_choice, apply_step_suggestions, suggest_step_choices,
    set_step_choice, ConflictDifferenceReport, DifferenceDetail, explain_target_with_diff,
    patch_template_for_target, SemanticMergeState, SemanticMergeStatus,
};
pub use compat::{
    ProfileConflict, shared_target_conflicts, collect_profile_conflict_report, ShadowedMod,
    losing_differences_for_mod, single_value_patch_document, ManualStepTarget, ManualStepTargetReport,
    ProviderDifference, protected_target_kind_for_context, is_documentation_target,
    is_config_conflict_target, DeployableMerge, semantic_merges_to_deploy,
};
use compat::merging_plugins_revision;
pub use content_identity::{sha256_bytes, sha256_file};
pub(crate) use content_identity::hash_tree;
pub use declared_dependencies::{
    DeclaredRequirement, DeclaredSatisfyReport, collect_declared_requirements,
    satisfy_declared_dependencies,
};
pub(crate) use declared_dependencies::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH,
};
pub use dependencies::{
    collect_dependency_status, fetch_dependency, write_catalog_template,
    DependencyFetch, DependencyStatus,
};
pub use doctor::{collect_doctor_report, print_last_run};
pub use doctor::{DoctorReport, Fact, Finding, Severity};
pub use engine_inspect::inspect_engine;
pub use experiment::{
    ExperimentDesign, ExperimentResults, compare_experiment_files, export_experiment,
    export_experiment_bundle, export_experiment_specification, read_experiment_design,
    read_experiment_results, verify_experiment, write_experiment_design, write_experiment_results,
};
pub(crate) use experiment::collect_experiment_record;
pub use executables::{Executable, read_executables, write_executables};
pub use game::{inspect_game, loader_label, folder_loader_layout};
pub use game::{
    ScriptDiagnostics, ScriptRuntimeLayout, ScriptRuntimeState, FolderLoaderLayout, script_runtime_layout,
    collect_script_diagnostics, detect_script_runtime, installed_plugin_folder, legacy_generation,
};
pub use game_compat::{
    GameCompatStatus, apply_readme_compat_heuristic, evaluate_all_game_compat, evaluate_mod_game_compat,
    refresh_game_version,
};
pub use game_compat::{GameCompatEvaluation, read_game_version_info};
pub(crate) use game_version::detect_game_version;
pub use gc::{DEFAULT_GC_KEEP, GcOptions, run_gc, run_gc_with};
pub use gc::GcReport;
pub use infrastructure::{
    infrastructure_provider_files, infrastructure_requirement, has_game_program, inspect_infrastructure,
};
pub use import::{
    ImportRequest, OptionSelection, RootRefresh, import_package_with_options,
    import_package_with_options_as, preview_import, authorized_operation_plan, preview_import_operation,
};
pub use import::{
    import_mod_id, import_package_with_options_as_preserving_capture, read_import_manifest,
    target_template, PackageOption, PackageOutline, import_chosen_options, outline_package,
};
pub use downloaded_packages::{DownloadedPackage, downloads_folder, packages_in_folder};
pub use instances::{
    discovery_roots, load_instances, register_installs, resolve_instance_root, unregister_instance,
};
pub use instances::{last_used_instance_root, mark_instance_used};
pub(crate) use integrity::{
    is_profile_manifest_current, profile_manifest_hash, verify_library,
};
pub(crate) use inputs_revision::{is_profile_inputs_revision_current, profile_inputs_revision};
pub use membership::ProfileModSelection;
pub use membership::{
    remove_mod_from_profile_json, set_all_profile_mods, set_profile_mod_activation, set_profile_mods_on, set_profile_mod_order,
};
pub use membership::set_profile_mod_order_list;
pub use mod_config::{set_mod_config_review, write_mod_config_json};
pub use mod_config::{
    append_mod_config_install_root, update_mod_config_install_root,
    write_mod_config_json_with_source_mode,
};
pub use package_repair::repair_mod_config_package;
pub(crate) use package_repair::repair_lossy_path;
pub use mod_inspect::{ImportedMod, inspect_imported_mod, list_imported_mods};
pub use mod_meta::{ModDisplayOverride, read_mod_meta, set_mod_display_override};
pub use mod_meta::{ModMeta, write_mod_meta};
pub use display_meta::{DisplayBackfillReport, are_names_outdated, backfill_display_metadata, effective_display, list_display, read_display_meta};
pub(crate) use display_meta::write_display_meta;
pub use display_fetch::{DisplayRefreshOptions, refresh_display_metadata};
pub use display_fetch::DisplayRefreshReport;
pub use thumbnail::{decode_image_bytes, decode_image_file};
pub use vortex::{
    VortexDownload, VortexImportOptions, VortexImportReport,
    import_vortex_downloads, list_vortex_downloads, vortex_game_for_root, is_vortex_game_match,
    vortex_status,
};
pub use mod_remove::{LibraryRetention, plan_mod_removal, remove_mod};
pub use mod_remove::ModRemoval;
pub use folder_loader_cleanup::{apply_safe_doctor_fixes, offers_safe_fixes, prune_stale_managed_profiles, waiting_safe_fixes};
pub use loader_priority::{
    apply_folder_loader_priorities, folder_priorities_by_order, read_priority_overrides, write_priority_overrides,
};
pub use tool_package::{ToolPackageExportRequest, export_tool_package, inspect_tool_package, tool_package_target_label};
pub use cow::{
    CowBuildOptions, CowBuildReport, CowLaunchReport, active_environment_root,
    build_environment_with_options, rebuild_environment_with_options,
    build_environment_with_options_and_progress, rebuild_environment_with_options_and_progress,
    delete_environment, environment_status, launch_environment, LaunchWait,
    launch_environment_with_pid_hook, prepare_environment_for_launch,
    prepare_environment_for_launch_with_progress, is_environment_build_due, rebuild_environment,
    refresh_environment_folder_loader, verify_environment,
};
pub use cow::{CowBuildProgress, CowStatus, CowVerifyReport, should_link};
/// Tests across the crate build an environment with the default options.
#[cfg(test)]
pub use cow::build_environment;
pub use credentials::{
    clear_nexus_api_key, nexus_api_key, set_nexus_api_key,
};
pub use deployment::{
    DeploymentMode, deployment_mode_in, effective_deployment_mode, profile_deployment, set_profile_deployment,
};
pub use other_installs::other_installs_with;
pub use overwrite::collect_overwrite_files;
pub use vfs_engine::{VfsLaunchOptions, launch_profile_via_vfs, probe_vfs_provider};
pub use vfs_engine::VfsLaunchReport;
pub use vfs_plan::collect_vfs_mount_plan;
pub use vfs_provider::vfs_provider_status;
pub use overwrite_state::collect_overwrite_states;
pub use overwrite_state::ModOverwriteState;
pub use badge_cache::{
    BadgeCacheFile, badge_revision, load_badge_cache, store_badge_cache,
};
pub use capture_bridge::capture_provider_descriptors;
pub(crate) use content_store::ContentStore;
pub use update_provider::provider_descriptors;
pub use update_apply::{
    UpdateApplyProgress, UpdatePlan, apply_update_plan, build_update_plan, UpdatePlanRequest,
    UpdateApplyRequest, Redeployment, list_update_batches, rollback_update_batch, write_update_plan,
};
pub use update_apply::{UpdateApplyReport, UpdateBatch, UpdateRollbackReport, read_update_plan};
pub use operation::{
    apply_patch_operation, authorize_operation, begin_operation_execution,
    finish_operation_execution, list_operations, propose_deploy_operation,
    validate_install_plan_with_plugins,
    ExecutionRecord, VerificationRecord,
    propose_import_operation, propose_patch_operation, propose_rollback_operation,
    propose_update_operation, read_operation, record_operation_verification,
    require_authorized_deploy, require_authorized_import, require_authorized_patch,
        AuthorizedImportQuery,
    require_authorized_rollback, require_authorized_update,
};
pub use update_check::{UpdateCheckItem, check_updates_matching, read_update_cache};
pub use update_check::{
    UpdateCheckReport, check_updates, check_updates_in_profile, default_nexus_domain,
    required_dependency_ids,
};
pub use update_config::{
    confirm_mod_update_source, set_mod_game_compatibility, set_mod_release_version,
    set_mod_update_policy, set_mod_update_source,
};
pub use update_detect::detect_update_sources;
pub use update_detect::UpdateDetectReport;
pub use update_gc::prune_update_state;
pub use update_history::{list_mod_versions, restore_mod_version};
pub use update_history::{ModRollbackReport, ModVersionEntry};
pub use package_browse::browse_packages;
pub use preflight::{preflight_profile, preflight_profile_verified};
pub use preflight::PreflightOutcome;
pub use profile_bundle::{export_profile_bundle, import_profile_bundle, BundleImportRequest};
pub use profile_bundle::ProfileBundleImport;
pub use online_policy::{
    OnlinePolicy, online_launch_gate, profile_online_policy, set_profile_online_policy,
    set_profile_online_risk_acknowledged,
};
pub use online_policy::{
    OnlineReadiness, profile_online_readiness, is_profile_online_risk_acknowledged,
};
pub use option_select::{OptionSelectionReport, set_mod_option};
pub use storefront::{
    acquire_github_package, acquire_nexus_package, browse_package_source, fetch_github_asset,
    GithubAcquire, NexusAcquire,
    fetch_nexus_asset, install_storefront_package, read_storefront_catalog,
    resolve_github_package, resolve_nexus_package, save_external_catalog,
    search_github_packages, search_nexus_packages,
};
pub use support_bundle::write_support_bundle;
pub use steam::{
    collect_steam_status, collect_workshop_inventory, no_instances_error,
    collect_steam_library_inventory, render_steam_status, render_steam_libraries,
    render_workshop_inventory, steam_library_root_for_game,
};
pub use special_k::{
    SteamInstanceNames, collect_special_k_logs, collect_special_k_status, default_special_k_roots,
    render_special_k_logs, render_special_k_status, steam_instance_names,
};
pub use special_k::special_k_session_note;
pub use special_k_local::{
    install_special_k_local, remove_special_k_local, special_k_local_status,
};
pub use profile_diff::{collect_profile_diff, render_profile_diff};
pub use profile_diff::ProfileDiffReport;
pub use profiles::{
    ProfileCopyRequest, ProfileRenameRequest, ProfileRootEnabledState, ProfileRootSelector,
    add_mod_to_profile_json, copy_profile, create_profile, delete_profile, list_profiles,
    read_profile_display, set_profile_display, set_profile_variant, read_active_profile, rename_profile,
    set_profile_launch_args, set_profile_launch_executable, set_active_profile, set_profile_root_override,
    PinReach, set_profile_folder_priority, set_profile_ignore_file, set_profile_skip_file,
    set_profile_winner, set_profile_root_target, show_profile_json,
};
pub use profiles::{
    load_profile_for_edit, profile_launch_executable, profile_launch_settings, profile_variant,
    launch_variant, write_profile_json, write_profile_json_file,
};
pub use runtime_bridge::{
    RuntimeHookConfig, RuntimeCaptureSpec, ingest_runtime_response, request_runtime_capture,
    run_runtime_hook, runtime_bridge_status,
};
pub use save_facts::shown as shown_save_value;
pub use save_inspect::{inspect_save_file, open_save_document};
pub use plugin_saves::{
    CopyPlan, CopyRequest, SaveCodec, dump_save, edit_save, enumerate, fit_codec_preset, plan_copy, preset_edits, read_save,
    read_save_with, resolve,
};
pub use plugin_saves::{FieldEntry, FieldKind, PresetInfo, PluginSave};
pub use save_session::{
    BeginSaveSession, SaveSessionEnd, active_session, LiveSaves, begin_save_session, end_save_session,
    list_sessions, preflight_save_session, SessionPreflight, recover_save_sessions,
    record_session_game_exit, record_session_game_pid, run_managed_save_session,
};
pub use crash_history::{CrashHistory, KnownCrash, ModsChanged, SinceItRanWell, crash_history};
pub use save_session::{CutOffPlay, SaveSession, cut_off_session, finish_cut_off_play, recover_abandoned_sessions, read_session, SaveSessionRecovery, session_in_play};
pub use save_sets::{
    FolderHolder, SetSave, NewSaveSetSource, SaveRootSource, branch_save_set, CaptureOptions,
    CaptureRequest, capture_save_set, create_save_set, diff_save_revisions, ensure_environment_vault,
    import_save_revision, ImportSaveRevision, label_save_revision, activate_save_revision,
    link_save_artifact, unlink_save_artifact, BranchSaveSet, RevisionLabel, SaveArtifactKey,
    SaveArtifactLink, SaveRevisionTarget, list_save_sets, profile_save_set, prune_save_objects,
    read_save_set_index, is_save_set_present, set_profile_save_set,
};
pub use save_sets::{
    ListedSetSave, SaveSetDiff, SaveSetIndex, SaveSetRevision, SaveSetSummary, default_vault_name,
    save_objects_root,
};
#[cfg(any(test, feature = "test-support"))]
pub(crate) use saves::DocumentsAt;
pub use free_memory::free_memory;
pub use saves::{
    SavePolicyOverrides, observe_saves_for_journal, prune_save_snapshots, resolve_save_policy,
    DefaultSave, DefaultSaveOrigin, is_in_running_session, order_newest_first, resolve_default_save, scan_saves_for_rules, set_profile_save_policy,
    HistoryProgress, HistoryReadings, HistorySource, KeptSave, LeftOutSave, ProgressAtSave, SaveHistory, SavePlace, SaveReading, ShownSave,
    PlayPace, PlayTime, SessionProgress, play_history, play_history_with, progress_by_session, save_before, save_before_a_change, seconds_for_one,
    snapshot_saves,
};
pub use saves::{
    RunSnapshot, SaveFile, discover_save_root_for_rules, resolve_profile_default_save, SetHistory,
    SetRevisionSaves, profile_set_history,
};
pub use saves_reconstruction::{
    SaveProfileRecord, SnapshotOrigin, profile_for_save, record_current_saves, save_history,
    reconstruct_save, restore_history, restore_save_snapshot,
};
pub use saves_reconstruction::{SaveReconstruction, SaveSnapshotSummary, list_save_snapshots, newest_saves_in_snapshots};
pub use scan::scan_roots;
pub use separators::{Separator, read_separators, write_separators};
pub use state::init_state;
pub use state::ensure_state;
pub use run_plan::{PlanDetail, collect_run_plan_with_identity};
pub use run_plan::{RunPlan, RunPlanRoot, collect_run_plan, collect_run_plan_including_runtime};
pub(crate) use rules::priority_constraints;
pub use provenance::{collect_provenance_report, render_provenance_markdown};
pub use state_report::{collect_state_report, render_state_report_markdown};
pub use trash::{delete_trash_batch, empty_trash, list_trash, restore_trash};
pub use trash::{TrashBatch, copy_paths_to_trash};
pub use wrap::export_wrap;
pub use steam_intercept::{
    SteamInterceptReport, SteamInterceptRequest, SteamInterceptTarget, install_steam_intercept, remove_steam_intercept,
    restore_steam_intercept_backup, status_steam_intercept,
};
pub use state_backup::{
    StateBackupTarget, create_state_backup, list_state_backups, prune_orphan_state_backups,
    prune_state_backups, restore_state_backup, verify_state_backup,
};
pub use state_backup::{
    StateBackupEntry, StateBackupRestoreReport, StateWriteKind, before_game_state_write,
    before_global_state_write,
};
