/// A flag/value pair advances two arguments; verbosity steps are two levels.
const PAIR_STEP: usize = 2;
const VERBOSE_STEP: i32 = 2;
const OVERWRITE_LIST_LIMIT: usize = 20;
const MAX_POSITIONALS: usize = 2;
use crate::prelude::*;
use crate::workspace::{ProfileCopyRequest, ProfileModSelection, ProfileRootEnabledState, ProfileRootSelector};

const CONFIG_FLAG: &str = "--config";
const SEVEN_ZIP_FLAG: &str = "--7z";
const MOD_ROOTS_FLAG: &str = "--mod-roots";
const INSTALL_FLAG: &str = "--install";
const VARIANT_FLAG: &str = "--variant";
const LAUNCHER_FLAG: &str = "--launcher";
const PASSWORD_FLAG: &str = "--password";
const PASSWORD_FILE_FLAG: &str = "--password-file";
const PASSWORD_ENV_FLAG: &str = "--password-env";
const VERBOSE_FLAG: &str = "--verbose";
const VERBOSE_SHORT_FLAG: &str = "-v";
const TRACE_SHORT_FLAG: &str = "-vv";
const QUIET_FLAG: &str = "--quiet";
const QUIET_SHORT_FLAG: &str = "-q";
const ERROR_SHORT_FLAG: &str = "-qq";
const HELP_COMMAND: &str = "help";
const HELP_FLAG: &str = "--help";
const HELP_SHORT_FLAG: &str = "-h";
const VERSION_COMMAND: &str = "version";
const VERSION_FLAG: &str = "--version";
const VERSION_SHORT_FLAG: &str = "-V";
const GAME_FLAG: &str = "--game";
const PROFILE_FLAG: &str = "--profile";
const INCLUDE_FLAG: &str = "--include";
const EXCLUDE_FLAG: &str = "--exclude";
const MANIFEST_FLAG: &str = "--manifest";
const GAME_FLAG_REQUIRES_PATH: &str = "--game requires a path";
const PROFILE_FLAG_REQUIRES_NAME: &str = "--profile requires a name";
const INCLUDE_FLAG_REQUIRES_SOURCE_ROOT: &str = "--include requires a source root";
const EXCLUDE_FLAG_REQUIRES_SOURCE_ROOT: &str = "--exclude requires a source root";

pub(crate) fn main()
{
    let result = run();
    if let Err(err) = result
    {
        report_error(&err);
        std::process::exit(1);
    }
}

fn run() -> Result<(), AppError>
{
    let mut shell_arguments: Vec<String> = env::args().skip(1).collect();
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

    let mut shell_arguments = shell_arguments.into_iter();
    let Some(command) = shell_arguments.next() else {
        print_usage();
        return Ok(());
    };

    let command_arguments: Vec<String> = shell_arguments.collect();
    return dispatch_command(&command, command_arguments);
}

/// Rewrite the value of every `--game <path>` to the install's own root, so a
/// wrapper folder (Steam's GTA IV CE) names the folder the game runs from no
/// matter which command parses the flag.
fn normalize_game_flag_arguments(arguments: &mut [String]) -> Result<(), AppError>
{
    let mut index = 0;
    while index + 1 < arguments.len()
    {
        if arguments[index] == GAME_FLAG
        {
            let given = PathBuf::from(&arguments[index + 1]);
            let root = existing_game_root(&arguments[index + 1])?;
            if root != given
            {
                arguments[index + 1] = root.display().to_string();
            }
            index += PAIR_STEP;
            continue;
        }
        index += 1;
    }
    return Ok(());
}

/// Remove global `--verbose`/`--quiet` flags (usable anywhere on the line) and
/// resolve them to a console log level. Each `-v` raises verbosity, each `-q`
/// lowers it.
fn extract_verbosity_from_arguments(arguments: &mut Vec<String>) -> Option<crate::logging::Level>
{
    use crate::logging::Level;
    let mut verbosity: i32 = 0;
    let mut saw_flag = false;
    arguments.retain(|arg| match arg.as_str() {
        VERBOSE_SHORT_FLAG | VERBOSE_FLAG => {
            verbosity += 1;
            saw_flag = true;
            false
        }
        TRACE_SHORT_FLAG => {
            verbosity += VERBOSE_STEP;
            saw_flag = true;
            false
        }
        QUIET_SHORT_FLAG | QUIET_FLAG => {
            verbosity -= 1;
            saw_flag = true;
            false
        }
        ERROR_SHORT_FLAG => {
            verbosity -= VERBOSE_STEP;
            saw_flag = true;
            false
        }
        _ => true,
    });
    // No flag means "defer to the configured level"; a flag maps to a level.
    if !saw_flag
    {
        return None;
    }
    return Some(match verbosity {
        i if i <= -VERBOSE_STEP => Level::Error,
        -1 => Level::Warn,
        0 => Level::Info,
        1 => Level::Debug,
        _ => Level::Trace,
    });
}

/// Remove a global `--<flag> <value>` option (usable anywhere on the line) and
/// return its value. A trailing flag with no following value is dropped and
/// ignored rather than swallowing the next flag.
fn extract_flag_value_from_arguments(arguments: &mut Vec<String>, flag: &str) -> Option<String>
{
    let index = arguments.iter().position(|arg| arg == flag)?;
    arguments.remove(index);
    let value = arguments.get(index)?;
    if value.starts_with('-')
    {
        return None;
    }
    return Some(arguments.remove(index));
}

fn dispatch_command(command: &str, arguments: Vec<String>) -> Result<(), AppError>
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
        "backup" => handle_backup_command(arguments),
        "saves" => handle_saves_command(arguments),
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
        "vfs" => handle_vfs_command(arguments),
        "review" => handle_review_command(arguments),
        "review-queue" => handle_review_queue_command(arguments),
        "oiv" => handle_oiv_command(arguments),
        "preflight" => handle_preflight_command(arguments),
        "gc" => handle_garbage_collection_command(arguments),
        "trash" => handle_trash_command(arguments),
        "baseline" => handle_baseline_command(arguments),
        "modloader" => handle_modloader_command(arguments),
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
            Err(AppError::Usage(message))
        }
    };
}

fn should_arguments_request_help(arguments: &[String]) -> bool
{
    return arguments
        .iter()
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG);
}

fn handle_scan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let roots: Vec<PathBuf> = if arguments.is_empty() {
        default_mod_roots()
    } else {
        arguments.into_iter().map(PathBuf::from).collect()
    };
    if roots.is_empty()
    {
        return Err(usage_error(
            "no mod roots to scan; pass one or more folders, or set `mod_roots` in the config (config-init)",
        ));
    }
    return scan_roots(&roots);
}

/// `ui --steam-prompt`: the Steam launch shim opens the window to choose what
/// to play.
const STEAM_PROMPT_FLAG: &str = "--steam-prompt";
/// The exit code of a window the Steam prompt opened when its Play was used:
/// launch the active profile. The shim's `PLAY_ACTIVE_PROFILE_EXIT_CODE` must
/// equal it; "SA" in ASCII, so no error or crash code is mistaken for it.
const STEAM_PROMPT_PLAY_EXIT_CODE: i32 = 0x5341;

fn handle_ui_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let opener = if arguments.iter().any(|argument| argument == STEAM_PROMPT_FLAG) {
        crate::ui::UiOpener::SteamPrompt
    } else {
        crate::ui::UiOpener::User
    };
    let arguments = arguments
        .into_iter()
        .filter(|argument| argument != STEAM_PROMPT_FLAG)
        .collect();
    let game_root = optional_explicit_game_root_from_arguments(arguments)?;
    if crate::ui::run_ui(game_root, opener)? == crate::ui::UiClosed::PlayActiveProfile
    {
        std::process::exit(STEAM_PROMPT_PLAY_EXIT_CODE);
    }
    return Ok(());
}

/// Like [`optional_game_root_from_raw_arguments`], but returns `None` when the
/// user gave no folder, so the UI can fall back to the last-used folder rather
/// than always forcing the compiled default.
fn optional_explicit_game_root_from_arguments(arguments: Vec<String>) -> Result<Option<PathBuf>, AppError>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG => Ok(cursor.next_optional().map(PathBuf::from)),
        Some(path) => existing_game_root(&path).map(Some),
        None => Ok(None),
    };
}

fn handle_analyze_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let deep = arguments.iter().any(|argument| argument == "--deep");
    arguments.retain(|argument| argument != "--deep");
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    let report = analyze_package_with_options(
        &package_path,
        &game_root,
        AnalyzeOptions {
            deep,
        },
    )?;
    print_report(&report);
    return Ok(());
}

fn handle_dry_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = arguments.iter().any(|arg| arg == "--all-options");
    arguments.retain(|arg| arg != "--all-options");
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    // The preview describes what `install` copies, built as it builds it: the
    // content of an archive the package carries, not the carrier's listing,
    // which showed no operations for a package `install` does install.
    let analyzed = analyze_package(&package_path, &options.game_root)?;
    let report = crate::parsing::deployed_package_report(
        analyzed,
        |unpacked| analyze_package(unpacked, &options.game_root),
    )?;
    if include_all_options
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let plan = build_install_plan(&report, &options);
    print_install_plan(&plan);
    if options.write_manifest
    {
        write_package_manifest(&report, &plan)?;
        println!();
        let state_path = state_directory(&options.game_root);
        println!("manifest written under {}", state_path.display());
    }
    return Ok(());
}

/// A game folder the user typed, resolved to the install's own root. One that
/// does not exist is a typo, not a new game: a command made it, with a state
/// folder and records no game reads.
fn existing_game_root(typed: &str) -> Result<PathBuf, AppError>
{
    let root = crate::game::install_root_for(Path::new(typed));
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!("game folder not found: {}", root.display())));
    }
    return Ok(root);
}
