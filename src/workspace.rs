mod adopt;
mod archive_format;
mod asset_inspect;
mod artifact_inspect;
mod baseline;
mod bootstrap;
mod bootstrap_install;
mod bootstrap_plan;
mod compat;
mod completion_gate;
mod compose;
mod content_identity;
mod cow;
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
mod game_version;
mod gc;
mod import;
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
mod modloader_cleanup;
mod modloader_priority;
mod oiv;
mod online_policy;
mod option_select;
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
pub(crate) mod package_library;
pub(crate) mod package_problems;
mod preflight;
mod profile_bundle;
mod profile_patch;
mod profile_rules;
mod profiles;
mod provenance;
pub(crate) mod readme_scan;
mod review_queue;
mod rules;
mod run_plan;
mod runtime_bridge;
mod save_inspect;
mod sa_save;
mod save_session;
mod save_sets;
pub(crate) mod save_write;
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
mod state_backup;
mod storefront;
mod support_bundle;
mod trash;
mod wrap;

pub(crate) use adopt::{
    AdoptApply, AdoptReport, ProfileMerge, apply_adopt, collect_adopt_report};
pub(crate) use archive_format::{ArchiveEdit, write_edited_archive};
pub(crate) use asset_inspect::{
    extract_img_entry, inspect_img_archive, remove_img_entry, replace_img_entry,
    verify_img_archive,
};
pub(crate) use artifact_inspect::inspect_artifact;
pub(crate) use replay::{read_replay_trace, replay_report, simulate_replay, write_replay_jsonl};
pub(crate) use emulator::{
    EmulatorProfile, detect_emulators, launch_emulator_state,
    read_emulator_profiles, register_emulator,
};
pub(crate) use profile_patch::{
    AddProfilePatch, PatchMerge, PatchPreview, add_profile_patch, clear_profile_patches,
    export_profile_patches, import_profile_patches, list_profile_patches, merge_patch_document,
    preview_profile_patch,
};
pub(crate) use external_order::{
    ExternalOrderFormat, ImportOrderOptions, export_profile_order, import_profile_order,
};
pub(crate) use profile_rules::{RuleClear, update_profile_order_rules};
pub(crate) use load_order::{
    ConstraintReport, LoadOrderReport, MatchableMod, OrderedMod, apply_load_order, import_loot_order, match_mods,
    matchable_for, plan_load_order,
};
pub(crate) use load_order_export::export_loot_userlist;
pub(crate) use baseline::{BaselineDiff, create_baseline, diff_baseline};
pub(crate) use bootstrap::{BootstrapReport, collect_bootstrap_report, learn_bootstrap_baseline};
pub(crate) use bootstrap_plan::collect_bootstrap_plan;
pub(crate) use review_queue::collect_review_queue;
pub(crate) use bootstrap_install::{
    collect_bootstrap_installs, install_bootstrap, uninstall_bootstrap,
};
pub(crate) use dev_link::{
    DevLinkRequest, collect_local_packages, link_dev_folder,
    refresh_local_package, unlink_dev_package,
};
pub(crate) use foreign::{
    ForeignActivationReport, ForeignStateDiff, activate_profile_from_foreign, diff_foreign_state,
    read_installed_ini, scan_foreign_archives,
};
pub(crate) use preset_profile::{
    MixProfilePresetPlanRequest, MixProfilePresetRequest, PresetProfileDiffRequest,
    PresetProfileDifference, PresetProfileMixPlan, diff_profile_preset,
    mix_profile_preset, mix_profile_preset_plan,
};
pub(crate) use compose::{
    AssetFilter, ComposeOptions, ComposePick, ConfigFilter, ProfileConfig, compose_command_line,
    compose_package, compose_plan_document, list_profile_assets, list_profile_configs,
    read_compose_plan,
};
pub(crate) use completion_gate::{
    CompletionGateReport, collect_completion_gate, render_completion_gate_markdown,
};
pub(crate) use compat::{
    apply_compat_fixes, check_profile_compat, collect_conflict_differences, has_compat_rules,
    group_conflicts_by_asset_family,
    collect_cross_kind_collisions, collect_manual_step_collisions, collect_manual_step_inventory,
    collect_bootstrap_collisions,
    BootstrapCollision,
    collect_manual_step_targets,
    ProfileConflict, shared_target_conflicts,
    collect_profile_conflicts, collect_profile_conflict_report, collect_profile_modloader_conflicts,
    collect_mod_conflict_summary,
    CrossKindCollision,
    ModConflictReport, ShadowedMod, prefer_conflict_copy, pair_winners, ConflictPreference,
    losing_differences_for_mod, single_value_patch_document, clear_step_choice,
    apply_step_suggestions, suggest_step_choices,
    set_step_choice, ConflictDifferenceReport, ManualStepTarget,
    DifferenceDetail, ManualStepTargetReport, ProviderDifference, explain_target_with_diff,
    patch_template_for_target,
    protected_target_kind, protected_target_kind_for_context, is_documentation_target, is_config_conflict_target,
    DeployableMerge, SemanticMergeState, SemanticMergeStatus, semantic_merges_to_deploy,
};
use compat::merging_plugins_revision;
pub(crate) use content_identity::{hash_tree, sha256_bytes, sha256_file};
pub(crate) use declared_dependencies::{
    DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
    DECLARED_STATUS_VERSION_MISMATCH,
    DeclaredRequirement, DeclaredSatisfyReport, collect_declared_requirements,
    satisfy_declared_dependencies,
};
pub(crate) use dependencies::{
    collect_dependency_status, fetch_dependency, write_catalog_template,
    DependencyFetch, DependencyStatus,
};
pub(crate) use doctor::{DoctorReport, collect_doctor_report, print_last_run};
pub(crate) use engine_inspect::inspect_engine;
pub(crate) use experiment::{
    ExperimentDesign, ExperimentResults, collect_experiment_record,
    compare_experiment_files, export_experiment, export_experiment_bundle,
    export_experiment_specification, read_experiment_design, read_experiment_results,
    verify_experiment, write_experiment_design, write_experiment_results,
};
pub(crate) use executables::{Executable, read_executables, write_executables};
pub(crate) use game::{
    ScriptDiagnostics, ScriptRuntimeLayout, ScriptRuntimeState, ModloaderLayout, script_runtime_layout,
    collect_script_diagnostics, detect_script_runtime, inspect_game, installed_plugin_folder, legacy_generation,
    loader_label, modloader_layout,
};
pub(crate) use game_compat::{
    GameCompatEvaluation, GameCompatStatus, apply_readme_compat_heuristic,
    evaluate_all_game_compat, evaluate_mod_game_compat, read_game_version_info,
    refresh_game_version,
};
pub(crate) use game_version::{GameVersion, detect_game_version};
pub(crate) use gc::{DEFAULT_GC_KEEP, GcOptions, GcReport, run_gc, run_gc_with};
pub(crate) use infrastructure::{
    infrastructure_provider_files, infrastructure_requirement, inspect_infrastructure,
};
pub(crate) use import::{
    ImportRequest, OptionSelection, RootRefresh,
    import_mod_id, import_package_with_options, import_package_with_options_as,
    import_package_with_options_as_preserving_capture, preview_import,
    authorized_operation_plan, preview_import_operation,
    read_import_manifest, target_template,
};
pub(crate) use instances::{
    discovery_roots, last_used_instance_root, load_instances, mark_instance_used,
    register_installs,
    resolve_instance_root, unregister_instance,
};
pub(crate) use integrity::{
    is_profile_manifest_current, profile_manifest_hash, verify_library,
};
pub(crate) use inputs_revision::{is_profile_inputs_revision_current, profile_inputs_revision};
pub(crate) use membership::ProfileModSelection;
pub(crate) use membership::{
    remove_mod_from_profile_json, set_all_profile_mods, set_profile_mod_activation,
    set_profile_mod_order, set_profile_mod_order_list,
};
pub(crate) use mod_config::{
    append_mod_config_install_root, set_mod_config_review,
    update_mod_config_install_root, write_mod_config_json, write_mod_config_json_with_source_mode,
};
pub(crate) use package_repair::{repair_lossy_path, repair_mod_config_package};
pub(crate) use mod_inspect::{ImportedMod, inspect_imported_mod, list_imported_mods};
pub(crate) use mod_meta::{
    ModDisplayOverride, ModMeta, read_mod_meta, set_mod_display_override, write_mod_meta,
};
pub(crate) use display_meta::{
    backfill_display_metadata, effective_display, read_display_meta, write_display_meta,
};
pub(crate) use display_fetch::{
    DisplayRefreshOptions, DisplayRefreshReport, refresh_display_metadata,
};
pub(crate) use thumbnail::decode_image_file;
pub(crate) use vortex::{
    VortexDownload, VortexImportOptions, VortexImportReport,
    import_vortex_downloads, list_vortex_downloads, vortex_game_for_root, is_vortex_game_match,
    vortex_status,
};
pub(crate) use mod_remove::{LibraryRetention, ModRemoval, plan_mod_removal, remove_mod};
pub(crate) use modloader_cleanup::{apply_safe_doctor_fixes, offers_safe_fixes, prune_stale_managed_profiles};
pub(crate) use modloader_priority::{
    apply_modloader_priorities, read_modloader_overrides, write_modloader_overrides,
};
pub(crate) use oiv::{OivExportRequest, export_oiv, inspect_oiv_package, oiv_target_label};
pub(crate) use cow::{
    CowBuildOptions, CowBuildProgress, CowBuildReport, CowLaunchReport, CowStatus,
    CowVerifyReport, active_environment_root,
    build_environment_with_options,
    rebuild_environment_with_options,
    build_environment_with_options_and_progress, rebuild_environment_with_options_and_progress,
    delete_environment, environment_status, launch_environment, LaunchWait,
    launch_environment_with_pid_hook, prepare_environment_for_launch, prepare_environment_for_launch_with_progress, is_environment_build_due, rebuild_environment,
    refresh_environment_modloader, should_link, verify_environment,
};
/// Tests across the crate build an environment with the default options.
#[cfg(test)]
pub(crate) use cow::build_environment;
pub(crate) use credentials::{
    clear_nexus_api_key, nexus_api_key, set_nexus_api_key,
};
pub(crate) use deployment::{
    DeploymentMode, effective_deployment_mode, profile_deployment, set_profile_deployment,
};
pub(crate) use overwrite::collect_overwrite_files;
pub(crate) use vfs_engine::{
    VfsLaunchOptions, VfsLaunchReport, launch_profile_via_vfs, probe_vfs_provider,
};
pub(crate) use vfs_plan::collect_vfs_mount_plan;
pub(crate) use vfs_provider::vfs_provider_status;
pub(crate) use overwrite_state::{ModOverwriteState, collect_overwrite_states};
pub(crate) use badge_cache::{
    BadgeCacheFile, badge_revision, load_badge_cache, store_badge_cache,
};
pub(crate) use capture_bridge::capture_provider_descriptors;
pub(crate) use content_store::ContentStore;
pub(crate) use update_provider::provider_descriptors;
pub(crate) use update_apply::{
    UpdateApplyProgress, UpdateApplyReport, UpdateBatch, UpdatePlan, UpdateRollbackReport, apply_update_plan,
    build_update_plan, UpdatePlanRequest, UpdateApplyRequest,
    Redeployment, list_update_batches, read_update_plan, rollback_update_batch, write_update_plan,
};
pub(crate) use operation::{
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
pub(crate) use update_check::{
    UpdateCheckItem, UpdateCheckReport, check_updates, check_updates_in_profile,
    check_updates_matching, default_nexus_domain, read_update_cache, required_dependency_ids,
};
pub(crate) use update_config::{
    confirm_mod_update_source, set_mod_game_compatibility, set_mod_release_version,
    set_mod_update_policy, set_mod_update_source,
};
pub(crate) use update_detect::{UpdateDetectReport, detect_update_sources};
pub(crate) use update_gc::prune_update_state;
pub(crate) use update_history::{
    ModRollbackReport, ModVersionEntry, list_mod_versions, restore_mod_version,
};
pub(crate) use package_browse::browse_packages;
pub(crate) use preflight::{PreflightOutcome, preflight_profile, preflight_profile_verified};
pub(crate) use profile_bundle::{export_profile_bundle, import_profile_bundle, BundleImportRequest, ProfileBundleImport};
pub(crate) use online_policy::{
    OnlinePolicy, OnlineReadiness, online_launch_gate, profile_online_policy,
    profile_online_readiness, is_profile_online_risk_acknowledged, set_profile_online_policy,
    set_profile_online_risk_acknowledged,
};
pub(crate) use option_select::{OptionSelectionReport, set_mod_option};
pub(crate) use storefront::{
    acquire_github_package, acquire_nexus_package, browse_package_source, fetch_github_asset,
    GithubAcquire, NexusAcquire,
    fetch_nexus_asset, install_storefront_package, read_storefront_catalog,
    resolve_github_package, resolve_nexus_package, save_external_catalog,
    search_github_packages, search_nexus_packages,
};
pub(crate) use support_bundle::write_support_bundle;
pub(crate) use steam::{
    collect_steam_status, collect_workshop_inventory, no_instances_error,
    collect_steam_library_inventory, render_steam_status, render_steam_libraries,
    render_workshop_inventory, steam_library_root_for_game,
};
pub(crate) use special_k::{
    SteamInstanceNames, collect_special_k_logs, collect_special_k_status,
    default_special_k_roots, render_special_k_logs, render_special_k_status, special_k_session_note,
    steam_instance_names,
};
pub(crate) use special_k_local::{
    install_special_k_local, remove_special_k_local, special_k_local_status,
};
pub(crate) use profile_diff::{ProfileDiffReport, collect_profile_diff, render_profile_diff};
pub(crate) use profiles::{
    ProfileCopyRequest, ProfileRenameRequest, ProfileRootEnabledState, ProfileRootSelector,
    add_mod_to_profile_json, copy_profile, create_profile, delete_profile, list_profiles,
    read_profile_display, set_profile_display,
    load_profile_for_edit, profile_launch_executable, profile_launch_settings, profile_variant, launch_variant,
    set_profile_variant,
    read_active_profile, rename_profile, set_profile_launch_args, set_profile_launch_executable,
    set_active_profile, set_profile_root_override,
    PinReach, set_profile_folder_priority, set_profile_ignore_file, set_profile_skip_file,
    set_profile_winner,
    set_profile_root_target, show_profile_json, write_profile_json, write_profile_json_file,
};
pub(crate) use runtime_bridge::{
    RuntimeHookConfig, RuntimeCaptureSpec, ingest_runtime_response, request_runtime_capture,
    run_runtime_hook, runtime_bridge_status,
};
pub(crate) use save_inspect::{inspect_save_file, open_save_document};
pub(crate) use sa_save::{
    FieldEntry, FieldKind, PresetInfo, SaSaveFile, SaveCodec, copy_state, dump_save, edit_save,
    enumerate, preset_edits, read_save, read_save_with, resolve,
};
pub(crate) use save_session::{
    BeginSaveSession, SaveSession, SaveSessionEnd, active_session,
    LiveSaves, begin_save_session, end_save_session, list_sessions, preflight_save_session,
    SessionPreflight,
    recover_abandoned_sessions, recover_save_sessions, record_session_game_exit, record_session_game_pid,
    run_managed_save_session, read_session,
    SaveSessionRecovery,
};
pub(crate) use save_sets::{
    FolderHolder, ListedSetSave, SetSave,
    NewSaveSetSource, SaveRootSource, SaveSetDiff, SaveSetIndex,
    SaveSetRevision, SaveSetSummary, branch_save_set,
    CaptureOptions, CaptureRequest, capture_save_set,
    create_save_set, default_vault_name, diff_save_revisions,
    ensure_environment_vault,
    import_save_revision, ImportSaveRevision, label_save_revision, activate_save_revision, link_save_artifact,
    unlink_save_artifact, BranchSaveSet, RevisionLabel, SaveArtifactKey, SaveArtifactLink,
    SaveRevisionTarget,
    list_save_sets,
    profile_save_set, prune_save_objects, read_save_set_index, is_save_set_present, save_objects_root,
    set_profile_save_set,
};
#[cfg(test)]
pub(crate) use saves::DocumentsAt;
pub(crate) use saves::{
    RunSnapshot, SaveFile, SavePolicyOverrides, discover_save_root_for_rules,
    observe_saves_for_journal, prune_save_snapshots, resolve_save_policy, DefaultSave, DefaultSaveOrigin, is_in_running_session, resolve_default_save, resolve_profile_default_save,
    scan_saves_for_rules, set_profile_save_policy, snapshot_saves, SetHistory, SetRevisionSaves, profile_set_history,
    LeftOutSave, ProgressAtSave, SaveReading, SetProgress, ShownSave, save_before,
};
pub(crate) use saves_reconstruction::{
    SaveProfileRecord, SaveReconstruction, SaveSnapshotSummary, SnapshotOrigin, list_save_snapshots, profile_for_save, record_current_saves, save_history,
    reconstruct_save, restore_history, restore_save_snapshot,
};
pub(crate) use scan::scan_roots;
pub(crate) use separators::{Separator, read_separators, write_separators};
pub(crate) use state::{ensure_state, init_state};
pub(crate) use run_plan::{
    PlanDetail, RunPlan, collect_run_plan, collect_run_plan_including_runtime, collect_run_plan_with_identity,
};
pub(crate) use rules::priority_constraints;
pub(crate) use provenance::{collect_provenance_report, render_provenance_markdown};
pub(crate) use state_report::{collect_state_report, render_state_report_markdown};
pub(crate) use trash::{TrashBatch, copy_paths_to_trash, delete_trash_batch, empty_trash, list_trash, restore_trash};
pub(crate) use wrap::export_wrap;
pub(crate) use steam_intercept::{
    SteamInterceptRequest, install_steam_intercept, remove_steam_intercept,
    restore_steam_intercept_backup, status_steam_intercept,
};
pub(crate) use state_backup::{
    StateBackupEntry, StateBackupRestoreReport, StateBackupTarget, StateWriteKind, before_game_state_write,
    before_global_state_write, create_state_backup, list_state_backups,
    prune_orphan_state_backups, prune_state_backups, restore_state_backup, verify_state_backup,
};
