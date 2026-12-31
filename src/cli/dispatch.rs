//! The top-level dispatcher: maps each command word to its handler, with the help and version words.

use crate::prelude::AppError;
use super::{print_command_help, handle_hex_command, handle_memory_command, handle_scan_command, handle_ui_command, handle_analyze_command, handle_dry_install_command, handle_install_command, handle_config_new_command, handle_import_command, handle_vortex_command, handle_emulator_command, handle_import_batch_command, handle_profile_json_command, handle_profile_display_command, handle_profile_export_command, handle_profile_import_command, handle_profile_add_command, handle_profile_show_command, handle_profile_diff_command, handle_profile_enable_command, handle_profile_disable_command, handle_profile_order_command, handle_profile_patch_command, handle_profile_patches_command, handle_profile_export_patches_command, handle_profile_import_patches_command, handle_profile_unpatch_command, handle_profile_ignore_command, Toggle, handle_profile_skip_command, handle_profile_winner_command, handle_step_choice_command, handle_step_suggest_command, handle_profile_priority_command, handle_profile_save_policy_command, handle_profile_remove_command, handle_prepare_run_command, handle_plan_run_command, handle_cleanup_run_command, handle_extract_stage_command, handle_rollback_command, handle_recover_command, handle_init_command, handle_config_init_command, handle_config_command, handle_profiles_command, handle_profile_new_command, handle_profile_use_command, handle_profile_copy_command, handle_profile_rename_command, handle_profile_delete_command, handle_profile_all_off_command, handle_profile_all_on_command, handle_profile_args_command, handle_profile_variant_command, handle_profile_launcher_command, handle_profile_online_command, handle_profile_root_command, handle_profile_root_target_command, handle_option_command, handle_game_command, handle_doctor_command, handle_last_run_command, handle_crash_dumps_command, handle_crash_report_command, handle_crash_callers_command, handle_windows_mode_command, handle_backup_command, handle_saves_command, handle_adopt_command, handle_bootstrap_command, handle_games_command, handle_steam_command, handle_bootstrap_plan_command, handle_bootstrap_install_command, BootstrapAction, handle_bootstrap_status_command, handle_support_bundle_command, handle_special_k_command, handle_deps_command, handle_fetch_command, handle_update_command, handle_operation_command, handle_environment_command, handle_launch_active_command, handle_launch_check_command, handle_launch_dialog_command, handle_vfs_command, handle_review_command, handle_review_queue_command, handle_tool_package_command, handle_preflight_command, handle_garbage_collection_command, handle_trash_command, handle_baseline_command, handle_folder_loader_command, handle_mod_command, handle_wrap_command, handle_profile_for_save_command, handle_reconstruct_command, handle_compat_command, handle_explain_command, handle_conflicts_command, handle_overwrites_command, handle_conflict_prefer_command, handle_preset_command, handle_compose_command, handle_assets_command, handle_configs_command, handle_dev_link_command, handle_dev_unlink_command, handle_experiment_command, handle_dev_status_command, handle_asset_command, handle_package_command, handle_packages_command, handle_progress_command, handle_map_command, handle_phone_command, handle_storefront_command, handle_runtime_hook_command, handle_engine_command, handle_foreign_command, handle_load_order_command, handle_report_command, handle_logs_command, print_usage, print_version, END_OF_OPTIONS};

pub(super) const HELP_COMMAND: &str = "help";

pub(super) const HELP_FLAG: &str = "--help";

pub(super) const HELP_SHORT_FLAG: &str = "-h";

pub(super) const VERSION_COMMAND: &str = "version";

pub(super) const VERSION_FLAG: &str = "--version";

pub(super) const VERSION_SHORT_FLAG: &str = "-V";

pub(super) fn dispatch_command(command: &str, arguments: Vec<String>) -> Result<(), AppError>
{
    // `<command> --help`/`-h` shows that command's help instead of erroring on an
    // unexpected flag. The `help`/`version` verbs handle their own arguments.
    if !matches!(
        command,
        HELP_COMMAND
            | HELP_FLAG
            | HELP_SHORT_FLAG
            | VERSION_COMMAND
            | VERSION_FLAG
            | VERSION_SHORT_FLAG
    ) && should_arguments_request_help(&arguments)
    {
        print_command_help(command);
        return Ok(());
    }
    return match command
    {
        "scan" => handle_scan_command(arguments),
        "ui" => handle_ui_command(arguments),
        "analyze" | "plan" => handle_analyze_command(arguments),
        "dry-install" => handle_dry_install_command(arguments),
        "install" => handle_install_command(arguments),
        "config-new" => handle_config_new_command(arguments),
        "import" => handle_import_command(arguments),
        "vortex" => handle_vortex_command(arguments),
        "emulator" => handle_emulator_command(arguments),
        "import-batch" => handle_import_batch_command(arguments),
        "profile-json" => handle_profile_json_command(arguments),
        "profile-display" => handle_profile_display_command(arguments),
        "profile-export" => handle_profile_export_command(arguments),
        "profile-import" => handle_profile_import_command(arguments),
        "profile-add" => handle_profile_add_command(arguments),
        "profile-show" => handle_profile_show_command(arguments),
        "profile-diff" => handle_profile_diff_command(arguments),
        "profile-enable" => handle_profile_enable_command(arguments),
        "profile-disable" => handle_profile_disable_command(arguments),
        "profile-order" => handle_profile_order_command(arguments),
        "profile-patch" => handle_profile_patch_command(arguments),
        "profile-patches" => handle_profile_patches_command(arguments),
        "profile-export-patches" => handle_profile_export_patches_command(arguments),
        "profile-import-patches" => handle_profile_import_patches_command(arguments),
        "profile-unpatch" => handle_profile_unpatch_command(arguments),
        "profile-ignore" => handle_profile_ignore_command(arguments, Toggle::Enable),
        "profile-unignore" => handle_profile_ignore_command(arguments, Toggle::Disable),
        "profile-skip" => handle_profile_skip_command(arguments, Toggle::Enable),
        "profile-unskip" => handle_profile_skip_command(arguments, Toggle::Disable),
        "profile-winner" => handle_profile_winner_command(arguments, Toggle::Enable),
        "profile-unwinner" => handle_profile_winner_command(arguments, Toggle::Disable),
        "step-choice" => handle_step_choice_command(arguments, Toggle::Enable),
        "step-unchoice" => handle_step_choice_command(arguments, Toggle::Disable),
        "step-suggest" => handle_step_suggest_command(arguments),
        "profile-priority" => handle_profile_priority_command(arguments),
        "profile-save-policy" => handle_profile_save_policy_command(arguments),
        "profile-remove" => handle_profile_remove_command(arguments),
        "prepare-run" => handle_prepare_run_command(arguments),
        "plan-run" => handle_plan_run_command(arguments),
        "cleanup-run" => handle_cleanup_run_command(arguments),
        "extract-stage" => handle_extract_stage_command(arguments),
        "rollback" => handle_rollback_command(arguments),
        "recover" => handle_recover_command(arguments),
        "init" => handle_init_command(arguments),
        "config-init" => handle_config_init_command(arguments),
        "config" => handle_config_command(arguments),
        "profiles" => handle_profiles_command(arguments),
        "profile-new" => handle_profile_new_command(arguments),
        "profile-use" => handle_profile_use_command(arguments),
        "profile-copy" => handle_profile_copy_command(arguments),
        "profile-rename" => handle_profile_rename_command(arguments),
        "profile-delete" => handle_profile_delete_command(arguments),
        "profile-all-off" => handle_profile_all_off_command(arguments),
        "profile-all-on" => handle_profile_all_on_command(arguments),
        "profile-args" => handle_profile_args_command(arguments),
        "profile-variant" => handle_profile_variant_command(arguments),
        "profile-launcher" => handle_profile_launcher_command(arguments),
        "profile-online" => handle_profile_online_command(arguments),
        "profile-root" => handle_profile_root_command(arguments),
        "profile-root-target" => handle_profile_root_target_command(arguments),
        "option" => handle_option_command(arguments),
        "game" => handle_game_command(arguments),
        "doctor" => handle_doctor_command(arguments),
        "last-run" => handle_last_run_command(arguments),
        "crash-dumps" => handle_crash_dumps_command(arguments),
        "crash-report" => handle_crash_report_command(arguments),
        "crash-callers" => handle_crash_callers_command(arguments),
        "windows-mode" => handle_windows_mode_command(arguments),
        "backup" => handle_backup_command(arguments),
        "saves" => handle_saves_command(arguments),
        "hex" => handle_hex_command(arguments),
        "memory" => handle_memory_command(arguments),
        "save-history" => handle_saves_command(arguments),
        "adopt" => handle_adopt_command(arguments),
        "bootstrap" => handle_bootstrap_command(arguments),
        "games" => handle_games_command(arguments),
        "steam" => handle_steam_command(arguments),
        "bootstrap-plan" => handle_bootstrap_plan_command(arguments),
        "bootstrap-install" => {
            handle_bootstrap_install_command(arguments, BootstrapAction::Install)
        }
        "bootstrap-uninstall" => {
            handle_bootstrap_install_command(arguments, BootstrapAction::Uninstall)
        }
        "bootstrap-status" => handle_bootstrap_status_command(arguments),
        "support-bundle" => handle_support_bundle_command(arguments),
        "sk" => handle_special_k_command(arguments),
        "deps" | "dependencies" => handle_deps_command(arguments),
        "fetch" => handle_fetch_command(arguments),
        "update" | "updates" => handle_update_command(arguments),
        "operation" => handle_operation_command(arguments),
        "environment" | "env" => handle_environment_command(arguments),
        "launch-active" => handle_launch_active_command(arguments),
        "launch-check" => handle_launch_check_command(arguments),
        "launch-dialog" => handle_launch_dialog_command(arguments),
        "vfs" => handle_vfs_command(arguments),
        "review" => handle_review_command(arguments),
        "review-queue" => handle_review_queue_command(arguments),
        "tool-package" => handle_tool_package_command(arguments),
        "preflight" => handle_preflight_command(arguments),
        "gc" => handle_garbage_collection_command(arguments),
        "trash" => handle_trash_command(arguments),
        "baseline" => handle_baseline_command(arguments),
        // domain-vocabulary: allow: stable CLI subcommand name
        "loader" => handle_folder_loader_command(arguments),
        "mod" => handle_mod_command(arguments),
        "wrap" => handle_wrap_command(arguments),
        "profile-for-save" => handle_profile_for_save_command(arguments),
        "reconstruct" => handle_reconstruct_command(arguments),
        "compat" => handle_compat_command(arguments),
        "explain" => handle_explain_command(arguments),
        "conflicts" => handle_conflicts_command(arguments),
        "overwrites" => handle_overwrites_command(arguments),
        "conflict-prefer" => handle_conflict_prefer_command(arguments),
        "preset" => handle_preset_command(arguments),
        "compose" => handle_compose_command(arguments),
        "assets" => handle_assets_command(arguments),
        "configs" => handle_configs_command(arguments),
        "dev-link" => handle_dev_link_command(arguments),
        "dev-unlink" => handle_dev_unlink_command(arguments),
        "experiment" => handle_experiment_command(arguments),
        "dev-status" => handle_dev_status_command(arguments),
        "asset" => handle_asset_command(arguments),
        "package" => handle_package_command(arguments),
        "packages" => handle_packages_command(arguments),
        "progress" => handle_progress_command(arguments),
        "map" => handle_map_command(arguments),
        "phone" => handle_phone_command(arguments),
        "storefront" => handle_storefront_command(arguments),
        "runtime-hook" => handle_runtime_hook_command(arguments),
        "engine" => handle_engine_command(arguments),
        "foreign" => handle_foreign_command(arguments),
        "load-order" => handle_load_order_command(arguments),
        "report" => handle_report_command(arguments),
        "logs" => handle_logs_command(arguments),
        HELP_COMMAND | HELP_FLAG | HELP_SHORT_FLAG => {
            match arguments.first()
            {
                Some(subcommand) => print_command_help(subcommand),
                None => print_usage(),
            }
            Ok(())
        }
        VERSION_COMMAND | VERSION_FLAG | VERSION_SHORT_FLAG => {
            print_version();
            Ok(())
        }
        _ => {
            let message = format!("unknown command `{command}`");
            Err(AppError::CommandLine(message))
        }
    };
}

/// Whether a command's own words ask for its help; what follows `--` is the
/// game's, not the manager's.
pub(super) fn should_arguments_request_help(arguments: &[String]) -> bool
{
    return arguments
        .iter()
        .take_while(|arg| *arg != END_OF_OPTIONS)
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG);
}
