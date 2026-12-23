// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
mod adapter_codecs;
mod archive_password;
mod capabilities;
mod cli;
mod constants;
mod game;
mod game_strategies;
mod game_launch;
mod logging;
mod model;
mod parsing;
mod planning;
mod platform;
mod reporting;
mod settings;
#[cfg(test)]
mod test_support;
mod ui;
mod workspace;

mod prelude
{
    #[cfg(test)]
    pub(crate) use crate::test_support::FixtureValue;
    pub(crate) use crate::cli::usage_error;
    pub(crate) use crate::platform::process::Tool;
    #[cfg(test)]
    pub(crate) use crate::test_support::{
        ADAPTER_IV, ADAPTER_ROW_2, ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED, ADAPTER_SA, ADAPTER_V,
    };
    #[cfg(test)]
    pub(crate) use crate::parsing::{detect_install_candidate, detect_install_candidate_with_rules};
    pub(crate) use crate::constants::{
        script_extensions, has_script_plugin_extension, has_script_extension,
    };
    pub(crate) use crate::archive_password::{
        archive_password, clear_archive_password, set_archive_password,
    };
    pub(crate) use crate::game::{
        GameInstall, GameVariant, SourceShape, discover_external_installs,
        discover_install_at, discover_installs, external_component_rules_for_root,
        external_save_spec_for_root, refuse_content_for_another_game,
    };
    pub(crate) use crate::game_launch::{
        ensure_supported_install, game_executable_path, game_executable_path_for_launch,
        game_executable_path_for_variant,
        launch_external_tool_from_arguments, launch_game_executable_with_launcher, GameLaunch,
    };
    pub(crate) use crate::logging::{log_debug, log_error, log_info, log_warn};
    pub(crate) use crate::model::{
        AppError, AppErrorKind, ArchiveEntryFields, CapabilityId, CandidateDetection, CandidateMetadata,
        CodecId, ComponentId, DestinationId, GameId, PackageId, StrategyId, VariantId,
        CommandOptions, CompletedPlanParts, Component, ComponentRule, ContextRule,
        CopyJournalContext, DisplayThumbnail, Activation, DryRun, ForceMode, HashDepth, RootShape, EffectiveDisplay, EntryClassificationState,
        ErrorContext, InstallApplyState,
        CandidateRootKey, InstallCandidate, InstallOperation, InstallPlan, ManifestInstallRoot, ModConfigJson, PlanPlacement, TargetStrategy,
        ModDisplayRecord, ProfileDisplay, humanize_mod_name, profile_display, profile_label,
        repair_mojibake, summarize_text,
        DeclaredDependency, ManualPayload, ModInstallRootJson, NestedArchiveInfo, PackageEntry,
        PackageKind, PackageMetadata, PackageRef, MultiVolumePart, external_container,
        multi_volume_part,
        PackageReport,
        ContentCategoryRule, PackageShape, PackageShapeRule, PackageSummary, classify_package_shape,
        PlanBuildCollections, PlanBuildContext, ProfileJson, ProfileModActivation, ProfileModEntry,
        ProfileOrderRule,
        ProfileRootOverride, ReadmeAction, ReadmeDocument, ReadmeInsight, ReadmeInsightKind,
        ReadmeConflictEntry, ReadmeOrderEntry,
        ReadmeInstruction, ResolvedSavePolicy, RunApplyState, RunInstallContext, AdoptStyle,
        CompatRuleFixKind, CompatRuleKind, CowEntryKind, DeployEventKind, DoctorProfile,
        GameCompatMode, GameCompatOrigin, HazardRuleKind, ReadmeOrderKind, ReviewState,
        RuntimeKind, SaveBackupMode, SavePolicy, SaveRules, SaveSpec, StrategyConcern, TargetKind,
        ContentViewerKind, CowBuildPhase, DeclaredDependencyKind, MetadataFormat, PackageShapeRuleKind, UpdatePolicyMode, UpdateSourceKind,
        GameVersionRange, ModGameCompatibility, ModUpdatePolicy, ModUpdateSource,
    };
    pub(crate) use crate::parsing::{
        backup_relative_for_destination, classify_component, classify_context, classify_risk,
        collect_files_following_links, collect_files_recursive, copy_tree_contents, detect_install_candidate_with_context, detect_option_group,
        ensure_destination_allowed, ensure_no_reparse_points, find_reparse_points,
        is_conditional_folder_name,
        extract_archive_entry_to_file, extract_archive_to_directory,
        extract_archive_to_named_staging, is_nested_archive_entry,
        list_archive_entries_native, list_archive_failed_error_detail,
        collect_manual_payloads, collect_manual_payloads_for_context, collect_package_metadata, is_documentation_path,
        recovered_manual_payloads,
        missing_7zip_error_for_package,
        path_from_package_root, parse_loot_rules, merge_loot_rules, document_text, LootRules,
        synthesize_unrecognized_payloads,
        read_mod_config_json,
        is_package_reads_in_process, read_package_bytes_file, read_package_text_file,
        read_profile_json, read_text_any_encoding, read_text_any_encoding_capped,
        read_text_keeping_lines,
        has_conflict_marker, is_conditional_conflict_advice,
        TextEncoding, decode_text_with_encoding, encode_text_strict,
        write_package_manifest,
        config_lines_unique_to, lines_unique_to, pair_lines_by_key, section_header_name,
        comparable_setting_value,
        VersionRelation, VersionScheme, infer_version_scheme, version_relation,
        version_scheme_from_label,
        ExtractBudget, LineAt, LinePair,
    };
    pub(crate) use crate::planning::{
        ContentCategory, ContentEntry, ContentIndex, IndexedMod, ModContentFlags, ModLoaderLogSummary,
        ModLoaderPriorities, RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RUN_RESULT_SUCCESS,
        RunOutcome, AnalyzeOptions, analyze_package, analyze_package_with_options,
        detected_option_sources,
        apply_install_plan_with_overrides, add_plugin_proposed_operations, asi_view, build_content_index, build_install_plan,
        build_install_plan_with_id,
        cleo_view, effective_install_roots, group_entries, interrupted_install,
        cached_content_hash, flush_hash_cache,
        locate_source_for_target, modloader_active_profile, modloader_conflicts,
        modloader_managed_profile_name, per_mod_flags, prepare_run, PrepareRunOptions,
        PrepareRunReport, record_deploy_event, read_deploy_history, latest_deploy_evidence,
        DeployEvidence,
        print_install_plan, print_recovered_manual_steps, read_modloader_log,
        read_modloader_priorities,
        GameFileRewrite, rewrite_game_file_journaled, should_skip_file, has_destination_winner_allowance, CopyPolicy,
        is_runtime_layer_file, is_save_file, destination_is_identical,
        install_root_destination, install_root_relative,
        winner_claims, is_winner_pattern_match,
        read_run_outcome_for_journal, recover_interrupted_install, rollback_journal,
        rollback_journal_with_options, sort_operations_for_apply, txid_from_journal,
        validate_rollback_plugins,
        write_run_outcome, RollbackOptions, RunLock, acquire_run_lock,
        materialize_profile_for_run_preflighted_with_force,
        apply_line_patches, diff_presets, inspect_preset, key_value_of_line, mix_preset_plan,
        mix_presets, preset_mix_plan_document, read_preset_document, read_preset_mix_plan,
        PresetDifference, LinePatch,
        PresetMixPlanPick, PresetValueAt, preset_patch_document,
        parse_profile_patches, render_profile_modloader_ini,
    };
    pub(crate) use crate::reporting::{
        MAX_CONTROL_FILE_BYTES, command_word, escape_value, has_extension_equal_to, extract_to_staging, file_name,
        find_seven_zip, human_bytes, human_datetime, is_documentation_folder_name,
        is_readme_name, is_reference_folder_name, is_superseded_folder_name, is_system_metadata_name,
        is_change_log_name,
        is_parenthesized_name, is_drive_segment, is_path_under_folder, compact_name,
        variant_family_key,
        is_text_document_name, is_translation_folder_name,
        is_legal_document_name, is_uninstall_path,
        json_escape, list_matching, normalize_path, option_family_root, option_tree_lines,
        package_id, print_report, file_stem, name_words, is_same_game_path,
        read_capped, safe_name, safe_profile_name, strip_utf8_bom,
        state_directory, unescape_value, unix_now, write_bytes_atomic, write_text_atomic,
        copy_file_atomic,
    };
    pub(crate) use crate::workspace::{
        CowBuildReport, CowLaunchReport, CowStatus, CowVerifyReport,
        DisplayRefreshOptions, DisplayRefreshReport, DeploymentMode,
        backfill_display_metadata, decode_image_file, effective_display,
        read_display_meta, refresh_display_metadata,
        write_display_meta,
        VortexDownload, VortexImportOptions, VortexImportReport,
        import_vortex_downloads, list_vortex_downloads, vortex_game_for_root, is_vortex_game_match,
        vortex_status,
        SaveSession, SaveSessionEnd, SaveSessionRecovery, SaveSetRevision, SaveSetSummary, preflight_save_session, SessionPreflight,
        record_session_game_exit, record_session_game_pid, run_managed_save_session,
        BadgeCacheFile, ModOverwriteState, badge_revision, load_badge_cache,
        store_badge_cache,
        inspect_engine,
        ExperimentDesign, ExperimentResults, capture_provider_descriptors,
        compare_experiment_files, export_experiment, export_experiment_bundle,
        export_experiment_specification, read_experiment_design, read_experiment_results,
        verify_experiment, write_experiment_design, write_experiment_results,
        ModRollbackReport, ModVersionEntry, provider_descriptors,
        UpdateApplyProgress, UpdateApplyReport, UpdateBatch, UpdateRollbackReport, UpdateCheckItem,
        UpdateCheckReport,
        UpdatePlan, apply_update_plan, read_update_plan,
        apply_patch_operation, authorize_operation, begin_operation_execution,
        finish_operation_execution, list_operations, propose_deploy_operation,
    ExecutionRecord, VerificationRecord,
        propose_import_operation, propose_patch_operation, propose_rollback_operation,
        propose_update_operation, read_operation, record_operation_verification,
        require_authorized_deploy, require_authorized_import, require_authorized_patch,
        AuthorizedImportQuery,
        require_authorized_rollback, require_authorized_update,
        CowBuildOptions, CowBuildProgress, build_environment_with_options,
        rebuild_environment_with_options,
        prepare_environment_for_launch,
        build_environment_with_options_and_progress, rebuild_environment_with_options_and_progress,
        build_update_plan, UpdatePlanRequest, UpdateApplyRequest, check_updates, check_updates_in_profile,
        check_updates_matching, clear_nexus_api_key, collect_overwrite_states,
        confirm_mod_update_source, delete_environment,
        UpdateDetectReport, detect_update_sources, environment_status, launch_environment, list_mod_versions,
        effective_deployment_mode, list_update_batches, nexus_api_key, profile_deployment, set_profile_deployment,
        prune_update_state, read_update_cache, rebuild_environment, required_dependency_ids,
        Redeployment, restore_mod_version, rollback_update_batch, active_session, begin_save_session,
        LiveSaves, end_save_session, list_sessions, recover_save_sessions, list_save_sets,
        ProfileDiffReport, collect_profile_diff, render_profile_diff,
        create_save_set, capture_save_set, branch_save_set, diff_save_revisions,
        CaptureOptions, CaptureRequest, SaveSetDiff, SaveSetIndex,
        ImportSaveRevision,
        default_vault_name, ensure_environment_vault,
        RuntimeHookConfig, RuntimeCaptureSpec, ingest_runtime_response, request_runtime_capture,
        run_runtime_hook, runtime_bridge_status,
        acquire_github_package, acquire_nexus_package, browse_package_source,
        GithubAcquire, NexusAcquire,
        fetch_github_asset, fetch_nexus_asset, install_storefront_package,
        read_storefront_catalog, resolve_github_package, resolve_nexus_package,
        save_external_catalog, search_github_packages, search_nexus_packages,
        inspect_img_archive, extract_img_entry, remove_img_entry, replace_img_entry,
        verify_img_archive,
        inspect_artifact,
        read_replay_trace, replay_report, simulate_replay, write_replay_jsonl,
        EmulatorProfile, detect_emulators, launch_emulator_state,
        read_emulator_profiles, register_emulator,
        inspect_save_file, open_save_document, import_save_revision,
        dump_save, read_save, edit_save, enumerate, resolve,
        copy_state, preset_edits, preset_list,
        FieldKind, SaSaveFile,
        label_save_revision, activate_save_revision,
        link_save_artifact,
        unlink_save_artifact,
        BranchSaveSet, RevisionLabel, SaveArtifactKey, SaveArtifactLink, SaveRevisionTarget,
        prune_save_objects, profile_save_set,
        set_profile_save_set, NewSaveSetSource, SaveRootSource, BeginSaveSession,
        read_save_set_index, is_save_set_present,
        set_mod_game_compatibility,
        set_mod_release_version, set_mod_update_policy, set_mod_update_source,
        set_nexus_api_key, verify_environment, collect_vfs_mount_plan,
        VfsLaunchOptions, VfsLaunchReport, launch_profile_via_vfs, probe_vfs_provider,
        launch_environment_with_pid_hook, LaunchWait, refresh_environment_modloader,
        vfs_provider_status, write_update_plan,
        SteamInterceptRequest, install_steam_intercept, remove_steam_intercept,
        restore_steam_intercept_backup, status_steam_intercept,
        StateBackupEntry, StateBackupRestoreReport, StateBackupTarget, StateWriteKind, before_game_state_write,
        before_global_state_write, create_state_backup,
        list_state_backups, prune_orphan_state_backups, prune_state_backups,
        restore_state_backup, verify_state_backup,
    };
    pub(crate) use crate::settings::{
        component_rules, configured_seven_zip, config_summary, context_rules, update_user_config,
        write_example_config,
    };
    pub(crate) use crate::workspace::{
        CleoDiagnostics, Executable, ModDisplayOverride, ModMeta, Separator,
        set_mod_display_override, read_profile_display, set_profile_display,
        add_mod_to_profile_json,
        apply_modloader_priorities, prune_stale_managed_profiles, apply_safe_doctor_fixes, collect_cleo_diagnostics, collect_overwrite_files,
        AdoptApply, AdoptReport, BootstrapReport, CleoRuntime, DoctorReport, check_profile_compat,
        ProfileMerge,
        apply_adopt,
        AssetFilter, ComposeOptions, ComposePick, ConfigFilter, ProfileConfig,
        compose_command_line, compose_package, compose_plan_document,
        list_profile_assets, list_profile_configs, read_compose_plan,
        ForeignActivationReport, ForeignStateDiff, activate_profile_from_foreign, diff_foreign_state,
        read_installed_ini, scan_foreign_archives,
        DevLinkRequest, collect_local_packages, link_dev_folder,
        refresh_local_package, unlink_dev_package,
        MixProfilePresetPlanRequest, MixProfilePresetRequest, PresetProfileDiffRequest,
        PresetProfileDifference, PresetProfileMixPlan,
        diff_profile_preset, mix_profile_preset, mix_profile_preset_plan,
        CompletionGateReport, collect_completion_gate, render_completion_gate_markdown,
        apply_compat_fixes, collect_conflict_differences, collect_manual_step_collisions,
        group_conflicts_by_asset_family,
        collect_cross_kind_collisions, collect_manual_step_inventory, collect_manual_step_targets,
        collect_bootstrap_collisions,
        BootstrapCollision, collect_bootstrap_plan, install_bootstrap, uninstall_bootstrap,
        collect_bootstrap_installs,
        collect_review_queue,
        collect_profile_conflicts, collect_profile_conflict_report, collect_profile_modloader_conflicts,
        ShadowedMod,
        CrossKindCollision,
        collect_mod_conflict_summary, ModConflictReport, prefer_conflict_copy, ConflictPreference,
        losing_differences_for_mod,
        single_value_patch_document, clear_step_choice, set_step_choice,
        apply_step_suggestions, suggest_step_choices,

        ConflictDifferenceReport, ManualStepTarget, ManualStepTargetReport, ProviderDifference,
        BaselineDiff, create_baseline, diff_baseline,
        pick_effective_winner, profile_winner_map, protected_target_kind, protected_target_kind_for_context, is_documentation_target,
        is_config_conflict_target,
        collect_adopt_report, collect_bootstrap_report, collect_doctor_report, copy_profile,
        apply_load_order, export_profile_order, import_loot_order, import_profile_order,
        export_loot_userlist,
        ExternalOrderFormat, ImportOrderOptions, RuleClear, update_profile_order_rules,
        plan_load_order, ConstraintReport, LoadOrderReport, OrderedMod,
        AddProfilePatch, PatchPreview, add_profile_patch, clear_profile_patches,
        PatchMerge, export_profile_patches, import_profile_patches, list_profile_patches,
        merge_patch_document, preview_profile_patch,
        create_profile, delete_profile,
        DifferenceDetail, explain_target_with_diff, learn_bootstrap_baseline, patch_template_for_target,
        collect_dependency_status, export_oiv, fetch_dependency,
        DependencyFetch, DependencyStatus,
        collect_declared_requirements, satisfy_declared_dependencies,
        DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
        DECLARED_STATUS_VERSION_MISMATCH,
        DeclaredRequirement, DeclaredSatisfyReport,
        OivExportRequest, inspect_oiv_package, oiv_target_label,
        write_catalog_template,
        run_gc, run_gc_with,
        PlanDetail, RunPlan, collect_run_plan, collect_run_plan_including_runtime, collect_run_plan_with_identity,
        DEFAULT_GC_KEEP, GcOptions, GcReport, list_trash, restore_trash, empty_trash, TrashBatch,
        LibraryRetention, ModRemoval, plan_mod_removal, remove_mod, export_wrap,
        GameCompatEvaluation, GameCompatStatus, GameVersion, apply_readme_compat_heuristic,
        detect_cleo_runtime,
        detect_game_version, ensure_state, evaluate_all_game_compat,
        evaluate_mod_game_compat, hash_tree, read_game_version_info,
        refresh_game_version,
        ImportRequest, OptionSelection, RootRefresh,
        import_mod_id, import_package_with_options, import_package_with_options_as,
        import_package_with_options_as_preserving_capture, preview_import,
        preview_import_operation,
        init_state, inspect_game, inspect_infrastructure, infrastructure_provider_files,
        infrastructure_requirement, list_profiles, load_instances,
        discovery_roots,
        mark_instance_used,
        PreflightOutcome, load_profile_for_edit, print_last_run, profile_launch_executable,
        profile_launch_settings, profile_variant, launch_variant, export_profile_bundle, import_profile_bundle, BundleImportRequest, ProfileBundleImport, set_profile_launch_executable,
        set_profile_variant,
        register_external_installs, register_installs, unregister_instance, resolve_instance_root, preflight_profile, preflight_profile_verified,
        browse_packages,
        read_active_profile, read_executables, read_import_manifest, read_mod_meta,
        read_modloader_overrides, read_separators, remove_mod_from_profile_json, rename_profile,
        ImportedMod, inspect_imported_mod, list_imported_mods,
        set_mod_config_review, repair_lossy_path, repair_mod_config_package,
        discover_save_root_for_policy, discover_save_root_for_rules, observe_saves_for_journal,
        prune_save_snapshots, resolve_save_policy, save_history, restore_history, scan_roots,
        SaveProfileRecord, SaveReconstruction, profile_for_save, reconstruct_save,
        scan_saves_for_rules, set_active_profile, set_all_profile_mods, set_profile_launch_args,
        OnlinePolicy, OnlineReadiness, online_launch_gate, profile_online_policy,
        profile_online_readiness, is_profile_online_risk_acknowledged, set_profile_online_policy,
        set_profile_online_risk_acknowledged,
        set_mod_option, OptionSelectionReport,
        collect_steam_status, no_instances_error,
        collect_workshop_inventory, render_steam_status, render_workshop_inventory,
        collect_steam_library_inventory, render_steam_libraries, steam_library_root_for_game,
        write_support_bundle,
        SteamInstanceNames, collect_special_k_status, default_special_k_roots,
        collect_special_k_logs, steam_instance_names,
        render_special_k_status, render_special_k_logs,
        sha256_file, snapshot_saves, SaveFile, SavePolicyOverrides, SaveSnapshotSummary,
        list_save_snapshots,
        record_current_saves, restore_save_snapshot, set_profile_save_policy,
        collect_state_report, render_state_report_markdown,
        collect_provenance_report, render_provenance_markdown,
        profile_manifest_hash, verify_library,
        set_profile_mod_activation, set_profile_mod_order, set_profile_mod_order_list,
        PinReach, set_profile_folder_priority, set_profile_ignore_file, set_profile_skip_file,
        set_profile_winner,
        set_profile_root_override, set_profile_root_target, show_profile_json, target_template,
        update_mod_config_install_root, write_executables, write_mod_config_json,
        write_mod_config_json_with_source_mode, write_mod_meta, write_modloader_overrides,
        write_profile_json, write_profile_json_file, write_separators,
    };
    pub(crate) use serde::{Deserialize, Serialize};
    pub(crate) use std::collections::{BTreeMap, BTreeSet, VecDeque};
    pub(crate) use std::env;
    pub(crate) use std::ffi::OsStr;
    pub(crate) use std::fmt;
    pub(crate) use std::fs;
    pub(crate) use std::io::{self, Write};
    pub(crate) use std::path::{Path, PathBuf};
    pub(crate) use std::process::{Command, ExitStatus};
    pub(crate) use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
}

/// A small JSON facade for external tools: research harnesses, XVPE-side
/// consumers and scripts.
#[doc = include_str!("../docs/api/api.md")]
pub mod api
{
    use crate::workspace::{
        collect_experiment_record, collect_provenance_report, compare_experiment_files,
        diff_save_revisions, environment_status, read_save_set_index, verify_environment,
        verify_experiment,
    };
    use std::path::Path;

        /// The portable experiment record for a profile, as JSON.
        #[doc = include_str!("../docs/api/experiment_record.md")]
    pub fn experiment_record(
        game_root: &Path,
        profile: &str,
    ) -> Result<String, String>
    {
        let record = collect_experiment_record(game_root, profile)
            .map_err(|err| err.to_string())?;
        return to_json_text(&record);
    }

    /// Compare a saved experiment record with the environment on disk.
    #[doc = include_str!("../docs/api/verify_experiment_record.md")]
    pub fn verify_experiment_record(
        game_root: &Path,
        record_path: &Path,
    ) -> Result<String, String>
    {
        let report = verify_experiment(game_root, record_path)
            .map_err(|err| err.to_string())?;
        return to_json_text(&report);
    }

    /// Library provenance: import identity, release/source metadata and
    /// captured version counts for every imported mod.
    #[doc = include_str!("../docs/api/provenance_report.md")]
    pub fn provenance_report(game_root: &Path) -> Result<String, String>
    {
        let report = collect_provenance_report(game_root)
            .map_err(|err| err.to_string())?;
        return to_json_text(&report);
    }

    /// Compare two saved experiment records without reading a current
    /// environment.
    #[doc = include_str!("../docs/api/compare_experiment_records.md")]
    pub fn compare_experiment_records(
        a_path: &Path,
        b_path: &Path,
    ) -> Result<String, String>
    {
        let report = compare_experiment_files(a_path, b_path)
            .map_err(|err| err.to_string())?;
        return to_json_text(&report);
    }

    /// A save set's revision index (manifests, providers, labels).
    #[doc = include_str!("../docs/api/save_set_index.md")]
    pub fn save_set_index(game_root: &Path, set: &str) -> Result<String, String>
    {
        let index = read_save_set_index(game_root, set)
            .map_err(|err| err.to_string())?;
        return to_json_text(&index);
    }

    /// The manifest diff between two save revisions.
    #[doc = include_str!("../docs/api/save_set_diff.md")]
    pub fn save_set_diff(
        game_root: &Path,
        set: &str,
        from: &str,
        to: &str,
    ) -> Result<String, String>
    {
        let diff = diff_save_revisions(game_root, set, from, to)
            .map_err(|err| err.to_string())?;
        return to_json_text(&diff);
    }

    /// The profile's environment status (built/stale/isolation/recipe).
    #[doc = include_str!("../docs/api/environment_status_json.md")]
    pub fn environment_status_json(
        game_root: &Path,
        profile: &str,
    ) -> Result<String, String>
    {
        let status = environment_status(game_root, profile)
            .map_err(|err| err.to_string())?;
        return to_json_text(&status);
    }

    /// Verify an environment's files against its manifest.
    #[doc = include_str!("../docs/api/environment_verify.md")]
    pub fn environment_verify(
        game_root: &Path,
        profile: &str,
    ) -> Result<String, String>
    {
        let report = verify_environment(game_root, profile)
            .map_err(|err| err.to_string())?;
        return to_json_text(&report);
    }

    fn to_json_text<Payload: serde::Serialize>(value: &Payload) -> Result<String, String>
    {
        return serde_json::to_string_pretty(value)
            .map_err(|err| format!("serialize API result: {err}"));
    }

    #[cfg(test)]
    mod tests
    {
        use crate::prelude::FixtureValue;
        use super::*;

        #[test]
        fn environment_status_json_is_parseable_with_no_environment()
        {
            let root = std::env::temp_dir().join(format!(
                "sa-mod-manager-api-{}-{}",
                std::process::id(),
                crate::reporting::unix_now()
            ));
            std::fs::create_dir_all(&root).fixture("create fixture");
            let text = environment_status_json(&root, "p").fixture("status");
            let value: serde_json::Value =
                serde_json::from_str(&text).fixture("valid JSON");
            assert_eq!(value.get("built"), Some(&serde_json::json!(false)));
            std::fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }
}

/// Run the command-line or desktop entry point.
#[doc = include_str!("../docs/api/run.md")]
pub fn run()
{
    cli::main();
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
