//! The program: its command line and the entry point. What it does is in `sa-mod-manager-engine`, its window in
//! `sa-mod-manager-desktop`.

mod cli;

pub use sa_mod_manager_engine::api;
use sa_mod_manager_desktop as ui;
use sa_mod_manager_engine::{
    byte_editing, byte_templates, capabilities, game, game_launch, live_memory, logging, machine_code, model, parsing, planning, reporting, settings, workspace,
};
#[cfg(test)]
use sa_mod_manager_engine::test_support;

mod prelude
{
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::test_support::FixtureValue;
    
    
    pub(crate) use sa_mod_manager_engine::archive_password::set_archive_password;
    pub(crate) use sa_mod_manager_engine::game::discover_installs;
    
    pub(crate) use sa_mod_manager_engine::game_launch::ensure_supported_install;
    pub(crate) use sa_mod_manager_engine::logging::{
        log_error, log_info, log_warn,
    };
    pub(crate) use sa_mod_manager_engine::model::{
        AppError, AppErrorKind, CommandOptions, Activation, DryRun, ForceMode, HashDepth,
        ErrorContext, PackageShape, ProfileModActivation, ResolvedSavePolicy, SaveBackupMode, SaveRootLookup, UpdatePolicyMode, UpdateSourceKind,
        GameVersionRange, ModGameCompatibility, ModUpdatePolicy, ModUpdateSource,
    };
    pub(crate) use sa_mod_manager_engine::parsing::{
        is_nested_archive_entry, read_mod_config_json, read_profile_json, encode_text_strict,
        write_package_manifest, pair_lines_by_key, LineAt, LinePair,
    };
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::parsing::collect_files_recursive;
    pub(crate) use sa_mod_manager_engine::planning::{
        AnalyzeOptions, analyze_package, analyze_package_with_options, detected_option_sources,
        apply_install_plan_with_overrides, build_install_plan, prepare_run, PrepareRunOptions, PrepareRunReport, print_install_plan,
        GameFileRewrite, rewrite_game_file_journaled, is_winner_pattern_match, recover_interrupted_install,
        rollback_journal, rollback_journal_with_options, sort_operations_for_apply,
        validate_rollback_plugins, RollbackOptions, RunLock, acquire_run_lock, diff_presets,
        inspect_preset, mix_preset_plan, mix_presets, preset_mix_plan_document, read_preset_document,
        read_preset_mix_plan, PresetMixPlanPick, preset_patch_document,
    };
    pub(crate) use sa_mod_manager_engine::reporting::{
        MAX_CONTROL_FILE_BYTES, extract_to_staging, human_bytes, human_datetime, normalize_path, option_tree_lines,
        package_id, print_report, read_capped, safe_name, safe_profile_name, state_directory, unix_now,
        write_bytes_atomic, write_text_atomic,
    };
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::reporting::escape_value;
    pub(crate) use sa_mod_manager_engine::workspace::{
        CowLaunchReport, DisplayRefreshOptions, DeploymentMode, backfill_display_metadata,
        effective_display, read_display_meta, refresh_display_metadata, VortexDownload,
        VortexImportOptions, VortexImportReport, import_vortex_downloads, list_vortex_downloads,
        vortex_game_for_root, is_vortex_game_match, vortex_status, SaveSessionEnd, preflight_save_session,
        SessionPreflight, record_session_game_exit, record_session_game_pid, run_managed_save_session,
        inspect_engine, ExperimentDesign, ExperimentResults, capture_provider_descriptors,
        compare_experiment_files, export_experiment, export_experiment_bundle,
        export_experiment_specification, read_experiment_design, read_experiment_results,
        verify_experiment, write_experiment_design, write_experiment_results, provider_descriptors,
        UpdateApplyProgress, UpdateCheckItem, UpdatePlan, apply_update_plan, apply_patch_operation,
        authorize_operation, begin_operation_execution, finish_operation_execution, list_operations,
        propose_deploy_operation, ExecutionRecord, VerificationRecord, propose_import_operation,
        propose_patch_operation, propose_rollback_operation, propose_update_operation, read_operation,
        record_operation_verification, require_authorized_deploy, require_authorized_import,
        require_authorized_patch, AuthorizedImportQuery, require_authorized_rollback,
        require_authorized_update, CowBuildOptions, build_environment_with_options,
        rebuild_environment_with_options, prepare_environment_for_launch, build_update_plan,
        UpdatePlanRequest, UpdateApplyRequest, check_updates_matching, clear_nexus_api_key,
        collect_overwrite_states, confirm_mod_update_source, delete_environment, detect_update_sources,
        environment_status, launch_environment, list_mod_versions, effective_deployment_mode,
        list_update_batches, nexus_api_key, profile_deployment, set_profile_deployment, prune_update_state,
        read_update_cache, rebuild_environment, Redeployment, restore_mod_version, rollback_update_batch,
        active_session, begin_save_session, LiveSaves, end_save_session, list_sessions,
        recover_save_sessions, list_save_sets, create_save_set,
        capture_save_set, branch_save_set, diff_save_revisions, CaptureOptions, CaptureRequest,
        ImportSaveRevision, ensure_environment_vault, RuntimeHookConfig, RuntimeCaptureSpec,
        ingest_runtime_response, request_runtime_capture, run_runtime_hook, runtime_bridge_status,
        acquire_github_package, acquire_nexus_package, browse_package_source, GithubAcquire, NexusAcquire,
        fetch_github_asset, fetch_nexus_asset, install_storefront_package, read_storefront_catalog,
        resolve_github_package, resolve_nexus_package, save_external_catalog, search_github_packages,
        search_nexus_packages, inspect_archive, extract_archive_entry, remove_archive_entry, replace_archive_entry,
        verify_archive, inspect_artifact, read_replay_trace, replay_report, simulate_replay,
        write_replay_jsonl, EmulatorProfile, detect_emulators, launch_emulator_state,
        read_emulator_profiles, register_emulator, inspect_save_file, open_save_document,
        import_save_revision, dump_save, read_save, enumerate, resolve, CopyRequest, plan_copy,
        fit_codec_preset, preset_edits, PluginSave, SaveCodec, read_save_with, label_save_revision, activate_save_revision,
        link_save_artifact, unlink_save_artifact, BranchSaveSet, RevisionLabel, SaveArtifactKey,
        SaveArtifactLink, SaveRevisionTarget, prune_save_objects, profile_save_set, set_profile_save_set,
        NewSaveSetSource, SaveRootSource, BeginSaveSession, read_save_set_index, is_save_set_present,
        set_mod_game_compatibility, set_mod_release_version, set_mod_update_policy, set_mod_update_source,
        set_nexus_api_key, verify_environment, collect_vfs_mount_plan, VfsLaunchOptions,
        launch_profile_via_vfs, probe_vfs_provider, launch_environment_with_pid_hook, LaunchWait,
        refresh_environment_folder_loader, vfs_provider_status, write_update_plan, SteamInterceptRequest,
        install_steam_intercept, remove_steam_intercept, restore_steam_intercept_backup,
        status_steam_intercept, StateBackupTarget, create_state_backup, list_state_backups,
        prune_orphan_state_backups, prune_state_backups, restore_state_backup, verify_state_backup,
        ModDisplayOverride, set_mod_display_override, read_profile_display, set_profile_display,
        add_mod_to_profile_json, prune_stale_managed_profiles, apply_safe_doctor_fixes, offers_safe_fixes,
        has_compat_rules, check_profile_compat, ProfileMerge, apply_adopt, AssetFilter, ComposeOptions,
        ComposePick, ConfigFilter, compose_package, compose_plan_document, list_profile_assets,
        list_profile_configs, read_compose_plan, ForeignActivationReport, ForeignStateDiff,
        activate_profile_from_foreign, diff_foreign_state, read_installed_ini, scan_foreign_archives,
        DevLinkRequest, collect_local_packages, link_dev_folder, refresh_local_package, unlink_dev_package,
        MixProfilePresetPlanRequest, MixProfilePresetRequest, PresetProfileDiffRequest,
        PresetProfileMixPlan, diff_profile_preset, mix_profile_preset, mix_profile_preset_plan,
        collect_completion_gate, render_completion_gate_markdown, apply_compat_fixes,
        collect_conflict_differences, collect_manual_step_collisions, group_conflicts_by_asset_family,
        collect_cross_kind_collisions, collect_manual_step_inventory, collect_manual_step_targets,
        collect_bootstrap_collisions, BootstrapCollision, collect_bootstrap_plan, install_bootstrap,
        uninstall_bootstrap, collect_bootstrap_installs, collect_review_queue, collect_profile_conflicts,
        collect_profile_folder_loader_conflicts, CrossKindCollision, collect_mod_conflict_summary,
        ModConflictReport, prefer_conflict_copy, pair_winners, ConflictPreference, clear_step_choice,
        set_step_choice, apply_step_suggestions, suggest_step_choices, ConflictDifferenceReport,
        create_baseline, diff_baseline, collect_adopt_report, collect_bootstrap_report,
        collect_doctor_report, copy_profile, apply_load_order, export_profile_order, import_loot_order,
        import_profile_order, export_loot_userlist, ExternalOrderFormat, ImportOrderOptions, RuleClear,
        update_profile_order_rules, plan_load_order, ConstraintReport, OrderedMod, AddProfilePatch,
        PatchPreview, add_profile_patch, add_profile_patch_operations, clear_profile_patches, PatchMerge, export_profile_patches,
        import_profile_patches, list_profile_patches, preview_profile_patch, create_profile,
        delete_profile, DifferenceDetail, explain_target_with_diff, learn_bootstrap_baseline,
        patch_template_for_target, collect_dependency_status, export_tool_package, fetch_dependency,
        DependencyFetch, DependencyStatus, collect_declared_requirements, satisfy_declared_dependencies,
        DeclaredRequirement, DeclaredSatisfyReport, ToolPackageExportRequest, inspect_tool_package,
        tool_package_target_label, write_catalog_template, run_gc, run_gc_with, PlanDetail,
        collect_run_plan_with_identity, DEFAULT_GC_KEEP, GcOptions, list_trash, restore_trash, empty_trash,
        LibraryRetention, plan_mod_removal, remove_mod, export_wrap, GameCompatStatus,
        apply_readme_compat_heuristic, evaluate_all_game_compat, evaluate_mod_game_compat,
        refresh_game_version, ImportRequest, OptionSelection, RootRefresh, import_package_with_options,
        import_package_with_options_as, preview_import, preview_import_operation, init_state, inspect_game,
        list_profiles, load_instances, print_last_run, export_profile_bundle,
        import_profile_bundle, BundleImportRequest, set_profile_launch_executable, set_profile_variant,
        register_installs, unregister_instance, resolve_instance_root, preflight_profile_verified,
        browse_packages, read_active_profile, read_mod_meta, remove_mod_from_profile_json, rename_profile,
        ImportedMod, inspect_imported_mod, list_imported_mods, set_mod_config_review,
        repair_mod_config_package, observe_saves_for_journal, prune_save_snapshots, resolve_save_policy,
        save_history, restore_history, scan_roots, SaveProfileRecord, profile_for_save, reconstruct_save,
        scan_saves_for_rules, set_active_profile, set_all_profile_mods, set_profile_launch_args,
        OnlinePolicy, online_launch_gate, profile_online_policy, set_profile_online_policy,
        set_profile_online_risk_acknowledged, set_mod_option, OptionSelectionReport, collect_steam_status,
        no_instances_error, collect_workshop_inventory, render_steam_status, render_workshop_inventory,
        collect_steam_library_inventory, render_steam_libraries, steam_library_root_for_game,
        write_support_bundle, SteamInstanceNames, collect_special_k_status, default_special_k_roots,
        collect_special_k_logs, steam_instance_names, render_special_k_status, render_special_k_logs,
        snapshot_saves, SavePolicyOverrides, SnapshotOrigin, record_current_saves, restore_save_snapshot,
        set_profile_save_policy, collect_state_report, render_state_report_markdown,
        collect_provenance_report, render_provenance_markdown, set_profile_mod_activation,
        set_profile_mod_order, PinReach, set_profile_folder_priority, set_profile_ignore_file,
        set_profile_skip_file, set_profile_winner, set_profile_root_override, set_profile_root_target,
        show_profile_json, write_mod_config_json,
    };
    pub(crate) use sa_mod_manager_engine::settings::{
        config_summary, update_user_config, write_example_config,
    };
    pub(crate) use serde::Serialize;
    pub(crate) use std::collections::{
        BTreeMap, BTreeSet, VecDeque,
    };
    pub(crate) use std::{
        env, fs,
    };
    pub(crate) use std::io::self;
    pub(crate) use std::path::{
        Path, PathBuf,
    };
    pub(crate) use std::process::Command;
    #[cfg(test)]
    pub(crate) use std::time::{SystemTime, UNIX_EPOCH};
}

/// Run the command-line or desktop entry point.
#[doc = include_str!("../docs/api/run.md")]
pub fn run()
{
    cli::main();
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
