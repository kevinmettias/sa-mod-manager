//! The window of the mod manager. It shows what `sa-mod-manager-engine` does and calls the same functions as the
//! command line; it decides nothing about a game itself.

mod actions;
mod graphics;
mod launch_dialog;
mod map_file;
mod preferences;
mod window;
mod state;
mod animations_setting;
mod taskbar_identity;
mod theme;
mod typed_path;
mod views;
mod widgets;

pub use window::{CaptureRequest, MapOpening, PHONE_MAP_STEP, PhoneMapRequest, PhoneMapSession, UiClosed, UiOpener, WorldAsked, run_ui, run_ui_capture};
pub use sa_mod_manager_phone_map::{own_address, qr_code};
pub use map_file::{write_map_picture, write_satellite_picture};
pub use launch_dialog::{BuildProgressRequest, LaunchChoiceRequest, LaunchErrorReport, run_launch_choice, run_launch_error, run_with_build_progress};

use sa_mod_manager_engine::{
    byte_editing, byte_templates, capabilities, declared_names, game, game_launch, live_memory, logging, machine_code, model, planning, settings, workspace,
};
#[cfg(test)]
use sa_mod_manager_engine::reporting;
#[cfg(test)]
use sa_mod_manager_engine::test_support;

mod prelude
{
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::test_support::FixtureValue;
    
    
    pub(crate) use sa_mod_manager_engine::archive_password::{
        clear_archive_password, set_archive_password,
    };
    pub(crate) use sa_mod_manager_engine::game::GameInstall;
    
    pub(crate) use sa_mod_manager_engine::game_launch::{
        game_executable_path, game_executable_path_for_launch, launch_external_tool_from_arguments,
        launch_game_executable_with_launcher, GameLaunch,
    };
    pub(crate) use sa_mod_manager_engine::logging::log_warn;
    pub(crate) use sa_mod_manager_engine::model::{
        AppError, CommandOptions, Activation, DryRun, ForceMode, EffectiveDisplay, ErrorContext,
        GameVersionRange, ModConfigJson, ModGameCompatibility, ModDisplayRecord, ProfileDisplay, humanize_mod_name, profile_display, profile_label,
        ModInstallRootJson, ProfileJson, ProfileModActivation, ProfileModEntry,
        ProfileRootOverride, ReadmeAction, ReadmeOrderEntry, ReadmeInstruction, ResolvedSavePolicy, RuntimeCapability, SaveBackupMode, SaveRootLookup,
    };
    pub(crate) use sa_mod_manager_engine::parsing::{
        path_from_package_root, read_mod_config_json, read_profile_json,
        pair_lines_by_key,
    };
    pub(crate) use sa_mod_manager_engine::planning::{
        ContentCategory, ContentEntry, ContentIndex, IndexedMod, ModContentFlags, ModFile, files_of_mod, FolderLoaderConflict, FolderLoaderLogSummary,
        FolderLoaderPriorities, RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RUN_RESULT_SUCCESS,
        RunOutcome, build_content_index, entries_of_newcomer,
        effective_install_roots, group_entries, interrupted_install, loader_conflicts, per_mod_flags, read_folder_loader_log, GameFileRewrite,
        rewrite_game_file_journaled, read_run_outcome_for_journal, recover_interrupted_install,
        rollback_journal, rollback_journal_with_options, txid_from_journal, write_run_outcome,
        RollbackOptions, RunLock, acquire_run_lock, materialize_profile_for_run_preflighted_with_force,
        key_value_of_line, read_preset_mix_plan, PresetDifference, PresetValueAt, is_winner_pattern_match,
    };
    pub(crate) use sa_mod_manager_engine::reporting::{
        MAX_CONTROL_FILE_BYTES, has_extension_equal_to, file_name, human_bytes, human_datetime, is_readme_name, local_datetime, local_day,
        json_escape, normalize_path, option_tree_lines, read_capped, safe_name, safe_profile_name, state_directory,
        unescape_value, unix_now, write_bytes_atomic, write_text_atomic,
    };
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::reporting::{escape_value, package_id};
    pub(crate) use sa_mod_manager_engine::workspace::{
        CowBuildReport, CowLaunchReport, CowStatus, CowVerifyReport, DisplayBackfillReport, DisplayRefreshOptions, DisplayRefreshReport,
        DeploymentMode, are_names_outdated, backfill_display_metadata, decode_image_file, effective_display, list_display, read_display_meta,
        refresh_display_metadata, VortexImportOptions, VortexImportReport, import_vortex_downloads, SaveSession,
        SaveSessionEnd, SaveSessionRecovery, SaveSetRevision, SaveSetSummary, preflight_save_session,
        SessionPreflight, record_session_game_exit, record_session_game_pid, run_managed_save_session,
        BadgeCacheFile, ModOverwriteState, badge_revision, load_badge_cache, store_badge_cache, export_experiment,
        verify_experiment, ModRollbackReport, ModVersionEntry, UpdateApplyProgress, UpdateApplyReport, UpdateBatch,
        UpdateRollbackReport, UpdateCheckItem, UpdateCheckReport, UpdatePlan, apply_update_plan, CowBuildOptions,
        CowBuildProgress, build_environment_with_options, rebuild_environment_with_options,
        prepare_environment_for_launch, build_environment_with_options_and_progress,
        rebuild_environment_with_options_and_progress, build_update_plan, UpdatePlanRequest, UpdateApplyRequest,
        check_updates, check_updates_in_profile, clear_nexus_api_key, collect_overwrite_states,
        confirm_mod_update_source, delete_environment, UpdateDetectReport, detect_update_sources,
        environment_status, launch_environment, list_mod_versions, list_update_batches, nexus_api_key,
        set_profile_deployment, prune_update_state, read_update_cache, rebuild_environment,
        required_dependency_ids, Redeployment, restore_mod_version, rollback_update_batch,
        list_sessions, recover_save_sessions, list_save_sets, ProfileDiffReport, collect_profile_diff,
        render_profile_diff, create_save_set, capture_save_set, diff_save_revisions, CaptureOptions,
        CaptureRequest, SaveSetDiff, SaveSetIndex, ImportSaveRevision, default_vault_name, inspect_archive,
        inspect_save_file, import_save_revision, enumerate, resolve, fit_codec_preset, FieldKind,
        PluginSave, SaveCodec, link_save_artifact, unlink_save_artifact, SaveArtifactKey,
        SaveArtifactLink, SaveRevisionTarget, profile_save_set, set_profile_save_set, NewSaveSetSource,
        SaveRootSource, BeginSaveSession, read_save_set_index, is_save_set_present, set_mod_game_compatibility,
        set_nexus_api_key, verify_environment, VfsLaunchOptions, VfsLaunchReport, launch_profile_via_vfs,
        launch_environment_with_pid_hook, LaunchWait, vfs_provider_status, write_update_plan,
        SteamInterceptRequest, install_steam_intercept, remove_steam_intercept,
        StateBackupEntry, StateBackupRestoreReport, StateBackupTarget, create_state_backup, list_state_backups,
        prune_state_backups, restore_state_backup, verify_state_backup, ScriptDiagnostics, Executable,
        ModDisplayOverride, ModMeta, Separator, set_mod_display_override, set_profile_display,
        add_mod_to_profile_json, apply_folder_loader_priorities, folder_priorities_by_order, prune_stale_managed_profiles, apply_safe_doctor_fixes,
        collect_script_diagnostics, collect_overwrite_files, AdoptApply, AdoptReport, BootstrapReport,
        DoctorReport, Fact, Finding, Severity, ProfileMerge, apply_adopt, AssetFilter, ConfigFilter, ProfileConfig, compose_command_line,
        list_profile_assets, list_profile_configs, DevLinkRequest, collect_local_packages, link_dev_folder,
        refresh_local_package, unlink_dev_package, MixProfilePresetPlanRequest, MixProfilePresetRequest,
        PresetProfileDiffRequest, PresetProfileDifference, PresetProfileMixPlan, diff_profile_preset,
        mix_profile_preset, mix_profile_preset_plan, CompletionGateReport, collect_completion_gate,
        collect_manual_step_collisions, collect_manual_step_inventory, collect_mod_conflict_summary,
        ModConflictReport, prefer_conflict_copy, pair_winners, ConflictPreference, losing_differences_for_mod,
        single_value_patch_document, clear_step_choice, set_step_choice, apply_step_suggestions,
        suggest_step_choices, ManualStepTarget, ManualStepTargetReport, ProviderDifference, BaselineDiff,
        create_baseline, diff_baseline, protected_target_kind_for_context, is_documentation_target,
        BootstrapInstallReport, BootstrapInstallStatus, collect_bootstrap_installs, install_bootstrap, uninstall_bootstrap,
        collect_adopt_report, collect_bootstrap_report, collect_doctor_report, copy_profile, apply_load_order,
        LoadOrderReport, AddProfilePatch, add_profile_patch, clear_profile_patches, PatchMerge,
        list_profile_patches, merge_patch_document, create_profile, delete_profile, DifferenceDetail,
        explain_target_with_diff, patch_template_for_target, collect_dependency_status, export_tool_package,
        fetch_dependency, DependencyFetch, DependencyStatus, ToolPackageExportRequest, run_gc, RunPlan, collect_run_plan,
        DEFAULT_GC_KEEP, GcReport, list_trash, restore_trash, empty_trash, TrashBatch, LibraryRetention,
        ModRemoval, remove_mod, export_wrap, GameCompatEvaluation, GameCompatStatus, apply_readme_compat_heuristic,
        ensure_state, evaluate_all_game_compat, evaluate_mod_game_compat, read_game_version_info,
        refresh_game_version, OptionSelection, RootRefresh, import_package_with_options, init_state,
        DownloadedPackage, PackageOption, PackageOutline, downloads_folder, import_chosen_options, outline_package, packages_in_folder,
        load_instances, mark_instance_used, PreflightOutcome, load_profile_for_edit, profile_launch_executable,
        profile_launch_settings, profile_variant, export_profile_bundle, import_profile_bundle,
        BundleImportRequest, ProfileBundleImport, set_profile_launch_executable, set_profile_variant,
        register_installs, unregister_instance, preflight_profile, read_active_profile, read_executables,
        read_import_manifest, read_mod_meta, read_priority_overrides, read_separators,
        remove_mod_from_profile_json, rename_profile, set_mod_config_review, resolve_save_policy, save_history,
        SaveReconstruction, reconstruct_save, scan_saves_for_rules, set_active_profile, set_all_profile_mods, set_profile_mods_on,
        set_profile_launch_args, OnlinePolicy, online_launch_gate, profile_online_policy,
        is_profile_online_risk_acknowledged, set_profile_online_policy, set_profile_online_risk_acknowledged,
        snapshot_saves, SaveFile, SavePolicyOverrides, SaveSnapshotSummary, SnapshotOrigin, list_save_snapshots,
        record_current_saves, restore_save_snapshot, set_profile_save_policy, collect_state_report,
        render_state_report_markdown, set_profile_mod_activation, set_profile_mod_order_list,
        set_profile_ignore_file, set_profile_skip_file, set_profile_winner, set_profile_root_override,
        set_profile_root_target, update_mod_config_install_root, write_executables, write_mod_meta,
        write_priority_overrides, write_separators,
    };
    #[cfg(test)]
    pub(crate) use sa_mod_manager_engine::workspace::write_profile_json;
    pub(crate) use sa_mod_manager_engine::settings::update_user_config;
    pub(crate) use serde::{
        Deserialize, Serialize,
    };
    pub(crate) use std::collections::{
        BTreeMap, BTreeSet,
    };
    pub(crate) use std::{fmt, fs};
    #[cfg(test)]
    pub(crate) use std::env;
    pub(crate) use std::ffi::OsStr;
    pub(crate) use std::io::Write;
    pub(crate) use std::path::{
        Path, PathBuf,
    };
    pub(crate) use std::process::ExitStatus;
    #[cfg(test)]
    pub(crate) use std::process::Command;
    pub(crate) use std::time::{
        Duration, Instant, SystemTime,
    };
}
