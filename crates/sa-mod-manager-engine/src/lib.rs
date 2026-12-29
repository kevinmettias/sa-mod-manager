//! What the mod manager does to a game folder, with no command line and no window: importing, profiles, planning,
//! deployment, rollback, environments, saves and starting games. What it knows about a game it asks the package crate.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
pub mod archive_password;
pub mod game;
mod game_strategies;
pub mod game_launch;
pub mod logging;
pub mod model;
pub mod parsing;
pub mod planning;
pub mod platform;
pub mod reporting;
pub mod settings;
pub mod workspace;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

pub use sa_mod_manager_byte_editing as byte_editing;
pub use sa_mod_manager_byte_templates as byte_templates;
pub use sa_mod_manager_live_memory as live_memory;
pub use sa_mod_manager_machine_code as machine_code;
pub use sa_mod_manager_packages as capabilities;
pub use sa_mod_manager_packages::adapter_codecs;
pub use sa_mod_manager_packages::declared_names;

mod prelude
{
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) use crate::test_support::FixtureValue;
    pub(crate) use sa_mod_manager_foundation::app_error::usage_error;
    pub(crate) use crate::platform::process::Tool;
    #[cfg(test)]
    pub(crate) use crate::test_support::{
        ADAPTER_IV, ADAPTER_ROW_2, ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED, ADAPTER_SA, ADAPTER_V,
    };
    
    pub(crate) use crate::declared_names::has_script_extension;
    pub(crate) use crate::archive_password::archive_password;
    pub(crate) use crate::game::{
        GameInstall, GameVariant, SourceShape, discover_installs, refuse_content_for_another_game,
    };
    pub(crate) use crate::game_launch::{
        ensure_supported_install, game_executable_path, game_executable_path_for_launch,
        game_executable_path_for_variant, launch_game_executable_with_launcher, GameLaunch,
    };
    pub(crate) use crate::logging::{log_debug, log_error, log_info, log_warn};
    pub(crate) use crate::model::{
        AppError, ArchiveEntryFields, CandidateDetection, CandidateMetadata, ComponentId, DestinationId, GameId,
        PackageId, StrategyId, CommandOptions, CompletedPlanParts, Component, ComponentRule, ContextRule,
        CopyJournalContext, DisplayThumbnail, Activation, DryRun, ForceMode, HashDepth, RootShape,
        EffectiveDisplay, EntryClassificationState, ErrorContext, InstallApplyState, CandidateRootKey,
        InstallCandidate, InstallOperation, InstallPlan, ManifestInstallRoot, ModConfigJson, PlanPlacement,
        TargetStrategy, ModDisplayRecord, ProfileDisplay, humanize_mod_name, profile_display, repair_mojibake,
        summarize_text, DeclaredDependency, ManualPayload, ModInstallRootJson, NestedArchiveInfo, PackageEntry,
        PackageKind, PackageMetadata, PackageRef, MultiVolumePart, multi_volume_part,
        PackageReport, PackageShape, PackageSummary, classify_package_shape, PlanBuildCollections,
        PlanBuildContext, ProfileJson, ProfileModActivation, ProfileModEntry, ProfileOrderRule,
        ProfileRootOverride, ReadmeAction, ReadmeDocument, ReadmeInsight, ReadmeInsightKind, ReadmeConflictEntry,
        ReadmeOrderEntry, ReadmeInstruction, ResolvedSavePolicy, RunApplyState, RunInstallContext, AdoptStyle,
        CompatRuleFixKind, CompatRuleKind, SaveBackupMode, SavePolicy, SaveRootLookup, SaveRules, SaveSpec,
        StrategyConcern, TargetKind, UpdatePolicyMode, UpdateSourceKind, GameVersionRange, ModGameCompatibility,
        ModUpdatePolicy, ModUpdateSource,
    };
    #[cfg(test)]
    pub(crate) use crate::model::{CodecId, RuntimeCapability, PackageShapeRuleKind};
    pub(crate) use crate::parsing::{
        backup_relative_for_destination, classify_component, classify_context, classify_risk,
        collect_files_following_links, collect_files_recursive, copy_tree_contents, detect_install_candidate_with_context, detect_option_group,
        ensure_destination_allowed, ensure_no_reparse_points, find_reparse_points,
        is_conditional_folder_name,
        extract_archive_entry_to_file, extract_archive_to_directory,
        extract_archive_to_named_staging, is_nested_archive_entry,
        list_archive_entries_native, list_archive_failed_error_detail, collect_manual_payloads_for_context, collect_package_metadata, is_documentation_path,
        recovered_manual_payloads,
        missing_7zip_error_for_package,
        path_from_package_root, parse_loot_rules, merge_loot_rules, document_text, LootRules,
        synthesize_unrecognized_payloads,
        read_mod_config_json,
        is_package_reads_in_process, read_package_bytes_file, read_package_text_file,
        read_profile_json, read_text_any_encoding_capped,
        read_text_keeping_lines,
        has_conflict_marker, is_conditional_conflict_advice,
        TextEncoding, decode_text_with_encoding, encode_text_strict,
        config_lines_unique_to, lines_unique_to, pair_lines_by_key, section_header_name,
        comparable_setting_value,
        VersionRelation, VersionScheme, infer_version_scheme, version_relation,
        ExtractBudget, LineAt,
    };
    pub(crate) use crate::planning::{
        ContentEntry, ContentIndex, IndexedMod, RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED,
        RUN_RESULT_SUCCESS, RunOutcome, analyze_package, detected_option_sources, build_content_index,
        build_install_plan_with_id, effective_install_roots, interrupted_install, cached_content_hash,
        flush_hash_cache, locate_source_for_target, record_deploy_event, read_deploy_history,
        latest_deploy_evidence, DeployEvidence, print_install_plan, print_recovered_manual_steps,
        read_folder_loader_log, read_folder_loader_priorities, should_skip_file, has_destination_winner_allowance,
        CopyPolicy, is_runtime_layer_file, is_save_file, destination_is_identical, install_root_destination,
        install_root_relative, WinnerClaims, winner_claims, is_winner_pattern_match, read_run_outcome_for_journal,
        rollback_journal, txid_from_journal, write_run_outcome, RunLock, acquire_run_lock, apply_line_patches,
        key_value_of_line, LinePatch, parse_profile_patches, render_profile_loader_config,
    };
    #[cfg(test)]
    pub(crate) use crate::planning::{
        ContentCategory, FolderLoaderPriorities, AnalyzeOptions, analyze_package_with_options, build_install_plan,
        prepare_run, PrepareRunOptions, materialize_profile_for_run_preflighted_with_force,
    };
    pub(crate) use crate::reporting::{
        MAX_CONTROL_FILE_BYTES, command_word, escape_value, has_extension_equal_to, file_name,
        find_seven_zip, human_bytes, human_datetime, is_documentation_folder_name,
        is_readme_name, is_reference_folder_name, is_superseded_folder_name, is_system_metadata_name,
        is_change_log_name,
        is_parenthesized_name, is_drive_segment, is_path_under_folder, compact_name,
        variant_family_key,
        is_text_document_name, is_translation_folder_name,
        is_legal_document_name, is_uninstall_path,
        json_escape, list_matching, normalize_path, option_family_root,
        package_id, file_stem, name_words, is_same_game_path,
        read_capped, safe_name, strip_utf8_bom,
        state_directory, unescape_value, unix_now, write_bytes_atomic, write_text_atomic,
        copy_file_atomic,
    };
    pub(crate) use crate::workspace::{
        CowVerifyReport, DisplayRefreshOptions, DeploymentMode, effective_display, read_display_meta,
        refresh_display_metadata, write_display_meta, SaveSession, SaveSetRevision, record_session_game_exit,
        record_session_game_pid, run_managed_save_session, ModOverwriteState, UpdateBatch, UpdatePlan,
        read_update_plan, environment_status, list_update_batches, profile_deployment, read_update_cache,
        rebuild_environment, list_sessions, ImportSaveRevision, inspect_artifact, import_save_revision,
        profile_save_set, SaveRootSource, BeginSaveSession, read_save_set_index, is_save_set_present,
        set_mod_game_compatibility, set_mod_release_version, set_mod_update_source, verify_environment,
        StateWriteKind, before_game_state_write, before_global_state_write,
    };
    #[cfg(test)]
    pub(crate) use crate::workspace::{
        UpdateCheckItem, CowBuildOptions, build_environment_with_options, list_mod_versions, create_save_set,
        capture_save_set, CaptureOptions, CaptureRequest, inspect_archive, open_save_document,
        link_save_artifact, SaveArtifactLink, SaveRevisionTarget, NewSaveSetSource, write_update_plan,
    };
    pub(crate) use crate::settings::{
        configured_seven_zip, context_rules,
    };
    pub(crate) use crate::workspace::{
        ModMeta, Separator, add_mod_to_profile_json, check_profile_compat, collect_local_packages,
        collect_cross_kind_collisions, BootstrapCollision, collect_bootstrap_plan, collect_bootstrap_installs,
        collect_profile_conflict_report, ShadowedMod, CrossKindCollision, suggest_step_choices, ManualStepTarget,
        ManualStepTargetReport, is_config_conflict_target, collect_bootstrap_report, collect_doctor_report,
        RuleClear, ConstraintReport, AddProfilePatch, add_profile_patch, add_profile_patch_operations, collect_declared_requirements,
        DECLARED_STATUS_AVAILABLE, DECLARED_STATUS_CONFLICTING, DECLARED_STATUS_MISSING,
        DECLARED_STATUS_VERSION_MISMATCH, DeclaredRequirement, inspect_tool_package, tool_package_target_label, PlanDetail,
        RunPlan, collect_run_plan_including_runtime, collect_run_plan_with_identity, GameCompatEvaluation,
        GameCompatStatus, detect_game_version, ensure_state, evaluate_mod_game_compat, hash_tree,
        read_game_version_info, ImportRequest, OptionSelection, RootRefresh, import_package_with_options,
        import_package_with_options_as_preserving_capture, inspect_infrastructure, load_profile_for_edit,
        profile_launch_executable, profile_launch_settings, profile_variant, launch_variant, preflight_profile,
        read_active_profile, read_import_manifest, read_mod_meta, read_priority_overrides, read_separators,
        inspect_imported_mod, list_imported_mods, repair_lossy_path, resolve_save_policy, save_history,
        restore_history, scan_saves_for_rules, set_active_profile, OnlinePolicy, OnlineReadiness,
        online_launch_gate, profile_online_policy, profile_online_readiness, is_profile_online_risk_acknowledged,
        collect_steam_status, collect_special_k_status, default_special_k_roots, steam_instance_names, sha256_file,
        SavePolicyOverrides, profile_manifest_hash, verify_library, set_profile_mod_order_list, target_template,
        write_mod_config_json_with_source_mode, write_priority_overrides, write_profile_json,
        write_profile_json_file,
    };
    #[cfg(test)]
    pub(crate) use crate::workspace::{
        ProfileMerge, create_baseline, create_profile, import_package_with_options_as, set_profile_variant,
        set_profile_online_policy, set_profile_online_risk_acknowledged, write_separators,
    };
    pub(crate) use serde::{Deserialize, Serialize};
    pub(crate) use std::collections::{BTreeMap, BTreeSet};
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
#[doc = include_str!("../../../docs/api/api.md")]
pub mod api
{
    use crate::workspace::{
        collect_experiment_record, collect_provenance_report, compare_experiment_files,
        diff_save_revisions, environment_status, read_save_set_index, verify_environment,
        verify_experiment,
    };
    use std::path::Path;

        /// The portable experiment record for a profile, as JSON.
        #[doc = include_str!("../../../docs/api/experiment_record.md")]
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
    #[doc = include_str!("../../../docs/api/verify_experiment_record.md")]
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
    #[doc = include_str!("../../../docs/api/provenance_report.md")]
    pub fn provenance_report(game_root: &Path) -> Result<String, String>
    {
        let report = collect_provenance_report(game_root)
            .map_err(|err| err.to_string())?;
        return to_json_text(&report);
    }

    /// Compare two saved experiment records without reading a current
    /// environment.
    #[doc = include_str!("../../../docs/api/compare_experiment_records.md")]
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
    #[doc = include_str!("../../../docs/api/save_set_index.md")]
    pub fn save_set_index(game_root: &Path, set: &str) -> Result<String, String>
    {
        let index = read_save_set_index(game_root, set)
            .map_err(|err| err.to_string())?;
        return to_json_text(&index);
    }

    /// The manifest diff between two save revisions.
    #[doc = include_str!("../../../docs/api/save_set_diff.md")]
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
    #[doc = include_str!("../../../docs/api/environment_status_json.md")]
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
    #[doc = include_str!("../../../docs/api/environment_verify.md")]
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
