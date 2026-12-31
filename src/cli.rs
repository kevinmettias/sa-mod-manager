mod global_options;
mod dispatch;
mod usage_text;
mod unknown_subcommand;
mod arguments;
mod asked_save;
mod game_root;
mod output_mode;
mod toggle;
mod confirmation;
mod install_options;
mod scan;
mod desktop_window;
mod install;
mod import;
mod config;
mod profile;
mod run_lifecycle;
mod report;
mod logs;
mod crash_dumps;
mod windows_mode;
mod support_bundle;
mod bootstrap;
mod adopt;
mod foreign;
mod load_order;
mod preset;
mod review;
mod doctor;
mod compatibility;
mod conflicts;
mod tool_package;
mod mods;
mod wrap_export;
mod preflight;
mod save_provenance;
mod trash;
mod folder_loader;
mod vanilla_baseline;
mod garbage_collection;
mod emulator;
mod vortex;
mod dependencies;
mod games;
mod steam;
mod special_k;
pub(crate) mod saves;
mod backup;
mod operation;
mod update;
mod environment;
mod launch_active;
mod launch_check;
mod launch_dialog;
mod vfs;
mod compose;
mod content_listing;
mod experiment;
mod package_browser;
mod package_library;
mod packages;
mod progress;
#[cfg(test)]
mod progress_tests;
mod map;
mod phone;
mod engine_inspect;
mod runtime_hook;
mod storefront;
mod archive_entries;
mod dev_links;
mod mod_option;
mod given;
mod hex;
mod record_lists;
mod memory;

use self::global_options::CONFIG_FLAG;
use self::global_options::SEVEN_ZIP_FLAG;
use self::global_options::MOD_ROOTS_FLAG;
use self::global_options::INSTALL_FLAG;
use self::global_options::VARIANT_FLAG;
use self::global_options::LAUNCHER_FLAG;
use self::global_options::PASSWORD_FLAG;
use self::global_options::PASSWORD_FILE_FLAG;
use self::global_options::PASSWORD_ENV_FLAG;
use self::global_options::normalize_game_flag_arguments;
use self::global_options::extract_verbosity_from_arguments;
use self::global_options::extract_flag_value_from_arguments;
use self::global_options::END_OF_OPTIONS;
use self::global_options::split_verbatim_from_arguments;
#[cfg(test)]
use self::global_options::SECOND_ARGUMENT_INDEX;
#[cfg(test)]
use self::global_options::FOURTH_ARGUMENT_INDEX;
use self::dispatch::dispatch_command;
use self::usage_text::print_usage;
use self::usage_text::print_version;
use self::usage_text::print_command_help;
use self::arguments::PROFILE_FLAG;
use self::arguments::PROFILE_FLAG_REQUIRES_NAME;
pub(crate) use sa_mod_manager_foundation::app_error::usage_error;
use self::arguments::CliArguments;
use self::game_root::GAME_FLAG;
use self::game_root::GAME_FLAG_REQUIRES_PATH;
use self::game_root::game_flag_value;
use self::game_root::optional_explicit_game_root_from_arguments;
use self::game_root::existing_game_root;
use self::game_root::optional_game_root_from_cli_arguments;
use self::game_root::game_root_from_cli_arguments;
use self::game_root::optional_game_root_from_raw_arguments;
use self::game_root::default_game_root_path;
use self::game_root::parse_game_root_from_arguments;
use self::output_mode::ReportFormat;
pub(crate) use self::output_mode::OutputMode;
use self::output_mode::print_json_report;
use self::toggle::Toggle;
use self::toggle::parse_on_off;
use self::confirmation::Confirmation;
use self::install_options::INCLUDE_FLAG;
use self::install_options::EXCLUDE_FLAG;
use self::install_options::options_from_cli_arguments;
use self::scan::handle_scan_command;
use self::hex::handle_hex_command;
use self::memory::handle_memory_command;
use self::scan::default_mod_roots;
use self::desktop_window::handle_ui_command;
use self::install::handle_analyze_command;
use self::install::handle_dry_install_command;
use self::install::handle_install_command;
use self::import::handle_config_new_command;
use self::import::handle_import_command;
use self::import::handle_import_batch_command;
use self::import::handle_extract_stage_command;
use self::config::handle_init_command;
use self::config::handle_config_command;
use self::config::handle_config_init_command;
use self::profile::handle_profile_json_command;
use self::profile::handle_profile_add_command;
use self::profile::handle_profile_show_command;
use self::profile::handle_profile_diff_command;
use self::profile::handle_profile_enable_command;
use self::profile::handle_profile_disable_command;
use self::profile::handle_profile_order_command;
use self::profile::handle_profile_patch_command;
use self::profile::handle_profile_export_patches_command;
use self::profile::handle_profile_import_patches_command;
use self::profile::handle_profile_patches_command;
use self::profile::handle_profile_unpatch_command;
use self::profile::handle_profile_remove_command;
use self::profile::handle_profile_use_command;
use self::profile::handle_profile_copy_command;
use self::profile::handle_profile_ignore_command;
use self::profile::handle_profile_skip_command;
use self::profile::handle_profile_save_policy_command;
use self::profile::handle_profile_winner_command;
use self::profile::handle_step_choice_command;
use self::profile::handle_step_suggest_command;
use self::profile::handle_profile_priority_command;
use self::profile::handle_profile_rename_command;
use self::profile::handle_profile_display_command;
use self::profile::handle_profile_delete_command;
use self::profile::handle_profile_args_command;
use self::profile::handle_profile_variant_command;
use self::profile::handle_profile_launcher_command;
use self::profile::handle_profile_online_command;
use self::profile::handle_profile_root_command;
use self::profile::handle_profile_root_target_command;
use self::profile::handle_profile_export_command;
use self::profile::handle_profile_import_command;
use self::profile::handle_profiles_command;
use self::profile::handle_profile_new_command;
use self::profile::handle_profile_all_off_command;
use self::profile::handle_profile_all_on_command;
use self::run_lifecycle::handle_plan_run_command;
use self::run_lifecycle::handle_prepare_run_command;
use self::run_lifecycle::handle_cleanup_run_command;
use self::run_lifecycle::handle_rollback_command;
use self::run_lifecycle::handle_recover_command;
use self::report::handle_report_command;
use self::logs::handle_logs_command;
use self::logs::handle_last_run_command;
use self::windows_mode::handle_windows_mode_command;
use self::crash_dumps::{handle_crash_callers_command, handle_crash_dumps_command, handle_crash_report_command};
use self::support_bundle::handle_support_bundle_command;
use self::bootstrap::handle_bootstrap_plan_command;
use self::bootstrap::BootstrapAction;
use self::bootstrap::handle_bootstrap_install_command;
use self::bootstrap::handle_bootstrap_status_command;
use self::bootstrap::handle_bootstrap_command;
use self::adopt::handle_adopt_command;
use self::foreign::handle_foreign_command;
use self::load_order::handle_load_order_command;
use self::preset::handle_preset_command;
use self::review::handle_review_queue_command;
use self::review::handle_review_command;
use self::doctor::handle_doctor_command;
use self::compatibility::handle_compat_command;
use self::conflicts::handle_conflicts_command;
use self::conflicts::handle_explain_command;
use self::conflicts::handle_conflict_prefer_command;
use self::conflicts::handle_overwrites_command;
use self::tool_package::handle_tool_package_command;
use self::mods::handle_mod_command;
#[cfg(test)]
use self::mods::handle_mod_rollback_command;
use self::wrap_export::handle_wrap_command;
use self::preflight::handle_preflight_command;
use self::save_provenance::handle_profile_for_save_command;
use self::save_provenance::handle_reconstruct_command;
use self::trash::handle_trash_command;
use self::folder_loader::handle_folder_loader_command;
use self::vanilla_baseline::handle_baseline_command;
use self::garbage_collection::handle_garbage_collection_command;
use self::emulator::handle_emulator_command;
use self::vortex::handle_vortex_command;
use self::dependencies::handle_deps_command;
use self::dependencies::handle_fetch_command;
use self::games::handle_game_command;
use self::games::handle_games_command;
use self::steam::handle_steam_command;
use self::special_k::handle_special_k_command;
use self::saves::handle_saves_command;
use self::saves::{find_save_roots_for_launch, save_roots_for_command};
use self::saves::save_root_sources;
use self::backup::handle_backup_command;
use self::operation::handle_operation_command;
use self::update::handle_update_command;
#[cfg(test)]
use self::update::parse_archives;
use self::environment::handle_environment_command;
use self::launch_active::handle_launch_active_command;
use self::launch_check::handle_launch_check_command;
use self::launch_dialog::handle_launch_dialog_command;
use self::vfs::handle_vfs_command;
use self::compose::handle_compose_command;
use self::content_listing::handle_assets_command;
use self::content_listing::handle_configs_command;
use self::experiment::handle_experiment_command;
use self::package_browser::handle_package_command;
use self::packages::handle_packages_command;
use self::progress::handle_progress_command;
use self::map::handle_map_command;
use self::phone::handle_phone_command;
use self::engine_inspect::handle_engine_command;
use self::runtime_hook::handle_runtime_hook_command;
use self::storefront::handle_storefront_command;
use self::archive_entries::handle_asset_command;
use self::dev_links::handle_dev_unlink_command;
use self::dev_links::handle_dev_link_command;
use self::dev_links::handle_dev_status_command;
use self::mod_option::handle_option_command;

use crate::prelude::*;

pub(crate) fn main()
{
    sa_mod_manager_engine::platform::user_folders::use_the_persons_folders();
    crate::logging::install_panic_recorder();
    crate::logging::record_package_warnings();
    let result = run();
    if let Err(err) = result
    {
        report_error(&err);
        // Every failure also lands in the shared log, whichever game folder it
        // was for and whether or not that folder's log was open yet: a failed
        // Steam launch reported nothing anywhere a reader could find it.
        crate::logging::record_command_failure(&err);
        std::process::exit(1);
    }
}

fn run() -> Result<(), AppError>
{
    let mut shell_arguments: Vec<String> = env::args().skip(1).collect();
    let verbatim = split_verbatim_from_arguments(&mut shell_arguments);
    normalize_game_flag_arguments(&mut shell_arguments)?;
    let cli_level = extract_verbosity_from_arguments(&mut shell_arguments);
    // Resolve `--config`/`--7z`/`--mod-roots` before any command touches settings,
    // so they win over env and config the way explicit overrides should.
    if let Some(config) = extract_flag_value_from_arguments(&mut shell_arguments, CONFIG_FLAG)
    {
        crate::settings::set_cli_config_path(PathBuf::from(config));
    }
    if let Some(seven_zip) = extract_flag_value_from_arguments(&mut shell_arguments, SEVEN_ZIP_FLAG)
    {
        crate::settings::set_cli_seven_zip(PathBuf::from(seven_zip));
    }
    if let Some(mod_roots) = extract_flag_value_from_arguments(&mut shell_arguments, MOD_ROOTS_FLAG)
    {
        let roots: Vec<PathBuf> = env::split_paths(&mod_roots)
            .filter(|path| !path.as_os_str().is_empty())
            .collect();
        crate::settings::set_cli_mod_roots(roots);
    }
    // Settings carry configured package roots, which `--install` selector
    // resolution needs to recognize an external-package game.
    crate::settings::ensure_initialized();
    // `--install` selects a registered game instance (or a direct path); it wins
    // over every other game-root source. `--variant` selects the executable
    // launch target inside that install.
    if let Some(selector) = extract_flag_value_from_arguments(&mut shell_arguments, INSTALL_FLAG)
    {
        let root = resolve_instance_root(&selector)?;
        crate::settings::set_cli_game_root(root);
    }
    if let Some(variant) = extract_flag_value_from_arguments(&mut shell_arguments, VARIANT_FLAG)
    {
        crate::settings::set_cli_variant(variant);
    }
    if let Some(launcher) = extract_flag_value_from_arguments(&mut shell_arguments, LAUNCHER_FLAG)
    {
        crate::settings::set_cli_launcher(launcher);
    }
    // Archive passwords are process-local and never persisted or logged. Prefer
    // the file/env forms so the secret is not visible in the process list.
    if let Some(file) = extract_flag_value_from_arguments(&mut shell_arguments, PASSWORD_FILE_FLAG)
    {
        let password = fs::read_to_string(&file)
            .with_context(|| format!("read password file {file}"))?;
        set_archive_password(password.trim_end_matches(['\r', '\n']).to_string());
    }
    if let Some(name) = extract_flag_value_from_arguments(&mut shell_arguments, PASSWORD_ENV_FLAG)
    {
        let password = env::var(&name).map_err(|err| {
            AppError::Usage(format!(
                "password environment variable `{name}` is not set: {err}"
            ))
        })?;
        set_archive_password(password);
    }
    if let Some(password) = extract_flag_value_from_arguments(&mut shell_arguments, PASSWORD_FLAG)
    {
        set_archive_password(password);
    }
    // A `-v`/`-q` flag wins; otherwise use the configured level (default Info).
    let level = cli_level.unwrap_or_else(crate::settings::configured_log_level);
    crate::logging::set_console_level(level);

    let mut shell_arguments = crate::capabilities::published_names::current_arguments(shell_arguments);
    shell_arguments.extend(verbatim);
    let mut shell_arguments = shell_arguments.into_iter();
    let Some(command) = shell_arguments.next() else {
        print_usage();
        return Ok(());
    };

    let command_arguments: Vec<String> = shell_arguments.collect();
    return dispatch_command(&command, command_arguments);
}

fn report_error(err: &AppError)
{
    // `AppError`'s Display already renders the full `context: cause` chain down to
    // the underlying OS error (see `AppError::Context`), so `{err}` prints the
    // whole story; the category only sets the prefix and any follow-up hint.
    match err.kind()
    {
        AppErrorKind::Usage => log_error!("error: {err}"),
        AppErrorKind::CommandLine => {
            log_error!("usage error: {err}");
            log_error!("run `sa-mod-manager help` for usage");
        }
        AppErrorKind::Tool => log_error!("tool error: {err}"),
        AppErrorKind::Io => log_error!("i/o error: {err}"),
    }
}

#[cfg(test)]
mod rollback_command_tests;

#[cfg(test)]
mod positional_game_root_tests;

#[cfg(test)]
mod modloader_prune_tests;

#[cfg(test)]
mod usage_coverage_tests;

#[cfg(test)]
mod package_install_tests;

#[cfg(test)]
mod mod_rollback_tests;

#[cfg(test)]
mod update_archive_tests;

#[cfg(test)]
mod game_flag_tests;
