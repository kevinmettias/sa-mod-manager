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

/// Rewrite the value of every `--game <path>` to the install's own root, so a
/// wrapper folder (Steam's GTA IV CE) names the folder the game runs from no
/// matter which command parses the flag.
fn normalize_game_flag_values(arguments: &mut [String])
{
    let mut index = 0;
    while index + 1 < arguments.len()
    {
        if arguments[index] == GAME_FLAG
        {
            let given = PathBuf::from(&arguments[index + 1]);
            let root = crate::game::install_root_for(&given);
            if root != given
            {
                arguments[index + 1] = root.display().to_string();
            }
            index += PAIR_STEP;
            continue;
        }
        index += 1;
    }
}

fn run() -> Result<(), AppError>
{
    let mut shell_arguments: Vec<String> = env::args().skip(1).collect();
    normalize_game_flag_values(&mut shell_arguments);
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
        let password = env::var(&name).map_err(|_| {
            AppError::Usage(format!("password environment variable `{name}` is not set"))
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

fn handle_ui_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_explicit_game_root_from_arguments(arguments);
    return crate::ui::run_ui(game_root);
}

/// Like [`optional_game_root_from_raw_arguments`], but returns `None` when the
/// user gave no folder, so the UI can fall back to the last-used folder rather
/// than always forcing the compiled default.
fn optional_explicit_game_root_from_arguments(arguments: Vec<String>) -> Option<PathBuf>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG => cursor.next_optional().map(PathBuf::from),
        Some(path) => Some(PathBuf::from(path)),
        None => None,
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
    let report = analyze_package(&package_path, &options.game_root)?;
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

fn handle_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let permanent = arguments.iter().any(|arg| arg == "--permanent");
    let force = arguments.iter().any(|arg| arg == "--force");
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--permanent" && arg != "--force" && arg != "--all-options");
    let mut operation_id: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut operation_iter = arguments.into_iter();
    while let Some(argument) = operation_iter.next()
    {
        if argument == "--operation"
        {
            let Some(value) = operation_iter.next()
            else
            {
                return Err(usage_error("--operation needs an operation id"));
            };
            operation_id = Some(value);
            continue;
        }
        filtered.push(argument);
    }
    arguments = filtered;
    if !permanent
    {
        return Err(usage_error(
            "install writes permanently; pass --permanent or use import/profile/prepare-run",
        ));
    }
    if operation_id.is_some()
        && arguments
            .iter()
            .any(|argument| argument == INCLUDE_FLAG || argument == EXCLUDE_FLAG)
    {
        return Err(usage_error(
            "install --operation cannot combine with --include/--exclude; the operation binds the analyzed plan",
        ));
    }
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    let report = analyze_package(&package_path, &options.game_root)?;
    if include_all_options.includes_all()
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let mut preflight_overrides = Vec::new();
    if let Some(shape) = report.shape
        && shape.needs_review()
    {
        if !force
        {
            return Err(AppError::Usage(format!(
                "{} is a {} package and needs review; inspect it, then pass --force to install",
                package_path.display(),
                shape.as_str()
            )));
        }
        preflight_overrides.push(format!(
            "package shape {} installed with --force",
            shape.as_str()
        ));
    }
    let (report, mut plan, authorized_digest) = if let Some(operation_id) = &operation_id
    {
        let operation = require_authorized_deploy(
            &options.game_root,
            operation_id,
            &package_path,
            include_all_options,
        )?;
        let Some(digest) = operation
            .proposal
            .as_ref()
            .map(|proposal| proposal.plan_digest.clone())
        else
        {
            return Err(AppError::Usage(format!(
                "operation {operation_id} binds no plan; propose the deployment again"
            )));
        };
        // Execute the plan the owner authorized, built as its preview built
        // it (the mod's stored option choices included), never a fresh one.
        let prepared = crate::workspace::authorized_operation_plan(
            &package_path,
            &options.game_root,
            include_all_options,
            &digest,
        )?;
        begin_operation_execution(&options.game_root, operation_id)?;
        (prepared.report, prepared.plan, Some(digest))
    }
    else
    {
        let plan = build_install_plan(&report, &options);
        (report, plan, None)
    };
    sort_operations_for_apply(&mut plan);
    let result = apply_install_plan_with_overrides(
        &package_path,
        &plan,
        &preflight_overrides,
    )
    .and_then(|_| write_package_manifest(&report, &plan));
    if let Some(operation_id) = &operation_id
    {
        match &result
        {
            Ok(()) => verify_authorized_deployment(DeploymentVerification {
                game_root: &options.game_root,
                operation_id,
                package_path: &package_path,
                include_all_options,
                authorized_digest: authorized_digest.as_ref(),
                package_id: &plan.package_id,
                planned_operations: plan.operations.len(),
            }),
            Err(err) =>
            {
                let _ = finish_operation_execution(
        &options.game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("permanent deployment failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &options.game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "deployment did not complete".to_string(),
            evidence: Vec::new(),
        },
        );
            }
        }
    }
    return result;
}

fn handle_config_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = arguments.iter().any(|arg| arg == "--all-options");
    arguments.retain(|arg| arg != "--all-options");
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    let report = analyze_package(&package_path, &options.game_root)?;
    if include_all_options
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let plan = build_install_plan(&report, &options);
    return write_mod_config_json(&report, &plan);
}

/// The facts needed to re-verify the plan a deployment was authorized for.
struct DeploymentVerification<'a>
{
    game_root: &'a Path,
    operation_id: &'a str,
    package_path: &'a Path,
    include_all_options: OptionSelection,
    authorized_digest: Option<&'a String>,
    package_id: &'a str,
    planned_operations: usize,
}

/// Record the deployment's success and whether its package plan still hashes
/// to the digest the owner authorized.
fn verify_authorized_deployment(verification: DeploymentVerification<'_>)
{
    let current = preview_import_operation(
        verification.package_path,
        verification.game_root,
        verification.include_all_options,
        None,
    )
    .ok()
    .map(|preview| preview.plan_digest);
    let verified = current.is_some() && current.as_ref() == verification.authorized_digest;
    let _ = finish_operation_execution(
        verification.game_root,
        verification.operation_id,
        ExecutionRecord {
            failed: false,
            summary: format!(
                "permanent deployment of `{}` completed",
                verification.package_id
            ),
            evidence: vec![format!(
                "{} planned operation(s)",
                verification.planned_operations
            )],
        },
    );
    let _ = record_operation_verification(
        verification.game_root,
        verification.operation_id,
        VerificationRecord {
            verified,
            summary: if verified
            {
                "the package plan is unchanged after deployment"
                    .to_string()
            }
            else
            {
                "the package plan could not be re-verified".to_string()
            },
            evidence: Vec::new(),
        },
    );
}

fn handle_import_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--all-options");
    let refresh_roots = arguments.iter().any(|arg| arg == "--refresh-roots");
    arguments.retain(|arg| arg != "--refresh-roots");
    let dry_run = arguments.iter().any(|arg| arg == "--dry-run");
    arguments.retain(|arg| arg != "--dry-run");
    let mut operation_id: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut operation_iter = arguments.into_iter();
    while let Some(argument) = operation_iter.next()
    {
        if argument == "--operation"
        {
            let Some(value) = operation_iter.next()
            else
            {
                return Err(usage_error("--operation needs an operation id"));
            };
            operation_id = Some(value);
            continue;
        }
        filtered.push(argument);
    }
    arguments = filtered;
    let mut as_id: Option<String> = None;
    let mut filtered: Vec<String> = Vec::new();
    let mut argument_iter = arguments.into_iter();
    while let Some(argument) = argument_iter.next()
    {
        if argument == "--as-id"
        {
            as_id = argument_iter.next();
            if as_id.is_none()
            {
                return Err(usage_error("--as-id needs a mod id"));
            }
            continue;
        }
        filtered.push(argument);
    }
    arguments = filtered;
    if operation_id.is_some()
        && arguments
            .iter()
            .any(|argument| argument == INCLUDE_FLAG || argument == EXCLUDE_FLAG)
    {
        return Err(usage_error(
            "import --operation cannot combine with --include/--exclude; the operation binds the analyzed plan",
        ));
    }
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    if dry_run
    {
        return preview_import(&package_path, &options, include_all_options, as_id.as_deref());
    }
    // Serialize imports with runs/cleanup so library and game state cannot race.
    let _run_lock = acquire_run_lock(&options.game_root)?;
    let Some(operation_id) = operation_id
    else
    {
        return import_package_with_options_as(ImportRequest {
            package: &package_path,
            options: &options,
            include_all_options: include_all_options.includes_all(),
            refresh_roots,
            as_id: as_id.as_deref(),
        });
    };
    if refresh_roots
    {
        return Err(usage_error(
            "import --operation cannot combine with --refresh-roots; the operation binds the analyzed plan",
        ));
    }
    let (_, preview) = require_authorized_import(AuthorizedImportQuery {
        game_root: &options.game_root,
        operation_id: &operation_id,
        package: &package_path,
        as_id: as_id.as_deref(),
        include_all_options: include_all_options.includes_all(),
    })?;
    begin_operation_execution(&options.game_root, &operation_id)?;
    let result = import_package_with_options_as(ImportRequest {
        package: &package_path,
        options: &options,
        include_all_options: include_all_options.includes_all(),
        refresh_roots: false,
        as_id: as_id.as_deref(),
    });
    if let Err(err) = result
    {
        let _ = finish_operation_execution(
        &options.game_root,
        &operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("import failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
        let _ = record_operation_verification(
        &options.game_root,
        &operation_id,
        VerificationRecord {
            verified: false,
            summary: "import did not complete, so no postcondition could be verified".to_string(),
            evidence: Vec::new(),
        },
        );
        return Err(err);
    }
    let present = inspect_imported_mod(&options.game_root, &preview.package_id)
        .ok()
        .flatten()
        .is_some();
    let _ = finish_operation_execution(
        &options.game_root,
        &operation_id,
        ExecutionRecord {
            failed: !present,
            summary: format!(
            "imported package `{}`{}",
            preview.package_id,
            if present { "" } else { " (not found afterwards)" }
        ),
            evidence: vec![format!("package identity {}", preview.package_identity)],
        },
        );
    let _ = record_operation_verification(
        &options.game_root,
        &operation_id,
        VerificationRecord {
            verified: present,
            summary: if present
        {
            format!("package `{}` is present in the library", preview.package_id)
        }
        else
        {
            format!(
                "package `{}` could not be found after import",
                preview.package_id
            )
        },
            evidence: Vec::new(),
        },
        );
    return Ok(());
}

fn is_batch_archive(name: &str) -> bool
{
    return is_nested_archive_entry(name) || name.to_ascii_lowercase().ends_with(".wrap");
}

fn handle_import_batch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = if arguments.iter().any(|arg| arg == "--all-options")
    {
        OptionSelection::IncludeAll
    }
    else
    {
        OptionSelection::DeclaredOnly
    };
    arguments.retain(|arg| arg != "--all-options");
    let refresh_roots = arguments.iter().any(|arg| arg == "--refresh-roots");
    arguments.retain(|arg| arg != "--refresh-roots");
    let mut cursor = CliArguments::new(arguments);
    let directory = PathBuf::from(cursor.required("folder of packages")?);
    let options = options_from_cli_arguments(cursor)?;
    if !directory.is_dir()
    {
        return Err(AppError::Usage(format!(
            "import-batch needs a folder of packages: {}",
            directory.display()
        )));
    }
    let mut packages = Vec::new();
    for entry in fs::read_dir(&directory)?.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_file()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if is_batch_archive(&name)
        {
            packages.push(path);
        }
    }
    packages.sort();
    if packages.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no package archives in {}",
            directory.display()
        )));
    }
    // Serialize the whole batch with runs/cleanup: imports mutate shared state.
    let _run_lock = acquire_run_lock(&options.game_root)?;
    let mut imported = 0usize;
    let mut failed = 0usize;
    for package in &packages
    {
        match import_package_with_options(
            package,
            &options,
            include_all_options,
            if refresh_roots
            {
                RootRefresh::Refresh
            }
            else
            {
                RootRefresh::Keep
            },
        )
        {
            Ok(()) => imported += 1,
            Err(err) => {
                failed += 1;
                println!("failed: {}: {err}", package.display());
            }
        }
    }
    println!(
        "imported {imported} of {} package(s) from {}",
        packages.len(),
        directory.display()
    );
    if failed > 0
    {
        return Err(AppError::Tool(format!(
            "{failed} package(s) failed to import"
        )));
    }
    return Ok(());
}

fn handle_profile_json_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor);
    // A skeleton for a new profile; an existing profile is refused, never
    // overwritten with an empty one.
    return create_profile(&game_root, &name);
}

fn handle_profile_add_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let config = cursor.required("mod config path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let config_path = PathBuf::from(config);
    return add_mod_to_profile_json(&game_root, &profile_name, &config_path);
}

fn handle_profile_show_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    return show_profile_json(&game_root, &profile_name);
}

fn handle_profile_enable_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_profile_activation_from_cli_arguments(arguments, ProfileModActivation::Enabled);
}

fn handle_profile_disable_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_profile_activation_from_cli_arguments(arguments, ProfileModActivation::Disabled);
}

fn handle_profile_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let order_text = cursor.required("load order")?;
    let order = parse_load_order(&order_text)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return set_profile_mod_order(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id }, order);
}

fn handle_profile_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut operation: Option<String> = None;
    let mut match_text: Option<String> = None;
    let mut line: Option<String> = None;
    let mut key: Option<String> = None;
    let mut value_text: Option<String> = None;
    let mut section: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            "--op" => operation = iter.next(),
            "--match" => match_text = iter.next(),
            "--line" => line = iter.next(),
            "--key" => key = iter.next(),
            "--value" => value_text = iter.next(),
            "--section" => section = iter.next(),
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if target.is_none()
                {
                    target = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "profile-patch takes a profile and one target path",
                    ));
                }
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-patch needs a profile name"))?;
    let target = target.ok_or_else(|| usage_error("profile-patch needs a target path"))?;
    let operation = operation.ok_or_else(|| {
        usage_error(
            "profile-patch needs --op replace-line|remove-line|insert-after|append-line|set-key|remove-key",
        )
    })?;
    return add_profile_patch(AddProfilePatch {
        game_root: &game_root,
        profile_name: &profile,
        target: &target,
        operation: &operation,
        match_text: match_text.as_deref(),
        line: line.as_deref(),
        key: key.as_deref(),
        value: value_text.as_deref(),
        section: section.as_deref(),
    });
}

fn handle_profile_export_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error(
                        "profile-export-patches takes one profile name",
                    ));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile =
        profile.ok_or_else(|| usage_error("profile-export-patches needs a profile name"))?;
    let output =
        output.ok_or_else(|| usage_error("profile-export-patches needs --output <path>"))?;
    let count = export_profile_patches(&game_root, &profile, &output)?;
    println!(
        "wrote {count} patch target(s) from profile `{profile}` to {}",
        output.display()
    );
    return Ok(());
}

fn handle_profile_import_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut replace = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut path: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--replace" => replace = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else
                {
                    return Err(usage_error(
                        "profile-import-patches takes a profile and one file",
                    ));
                }
            }
        }
    }
    let profile = profile
        .ok_or_else(|| usage_error("profile-import-patches needs a profile name"))?;
    let path =
        path.ok_or_else(|| usage_error("profile-import-patches needs a patch file"))?;
    let count = import_profile_patches(
        &game_root,
        &profile,
        &path,
        if replace
        {
            PatchMerge::Replace
        }
        else
        {
            PatchMerge::Merge
        },
    )?;
    println!(
        "imported {count} patch target(s) into profile `{profile}`{}",
        if replace { " (replaced)" } else { "" }
    );
    return Ok(());
}

const PATCH_PREVIEW_LINE_LIMIT: usize = 200;

fn print_patch_preview(report: &PatchPreview)
{
    println!("profile: {}", report.profile);
    println!("target : {}", report.target);
    println!("file   : {}", report.file);
    if !report.exists
    {
        println!(
            "the file does not exist yet; a run would journal patch_missing and skip it"
        );
        return;
    }
    println!(
        "operations: {}; applied: {}; unmatched: {}",
        report.operations,
        report.applied,
        report.unmatched.len()
    );
    for unmatched in &report.unmatched
    {
        println!("  unmatched: {unmatched}");
    }
    print_preview_lines("would add or change", &report.added, '+');
    print_preview_lines("would remove", &report.removed, '-');
    if report.added.is_empty() && report.removed.is_empty()
    {
        println!("the patches would not change the file");
    }
}

fn print_preview_lines(label: &str, lines: &[LineAt], sign: char)
{
    if lines.is_empty()
    {
        return;
    }
    println!("{label} ({} line(s)):", lines.len());
    for line in lines.iter().take(PATCH_PREVIEW_LINE_LIMIT)
    {
        println!("  {sign} L{}: {}", line.line, line.text);
    }
    if lines.len() > PATCH_PREVIEW_LINE_LIMIT
    {
        println!("  ... and {} more", lines.len() - PATCH_PREVIEW_LINE_LIMIT);
    }
}

fn handle_profile_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut preview: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--preview" => {
                preview = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--preview needs a target path"))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("profile-patches takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if let Some(target) = preview
    {
        let report = preview_profile_patch(&game_root, &profile, &target)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize patch preview: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_patch_preview(&report);
        return Ok(());
    }
    let patches = list_profile_patches(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&patches)
            .map_err(|err| AppError::Tool(format!("serialize patches: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {profile}");
    if patches.is_empty()
    {
        println!("no line patches");
        return Ok(());
    }
    for (target, operations) in patches
    {
        println!("{target}:");
        for operation in operations.as_array().into_iter().flatten()
        {
            print_patch_operation(operation);
        }
    }
    return Ok(());
}

/// One line of the `profile-patches` listing: key operations show their key,
/// value and section; text operations show their match and replacement.
fn print_patch_operation(operation: &serde_json::Value)
{
    let op = operation
        .get("op")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let key = operation
        .get("key")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if !key.is_empty()
    {
        let value = operation
            .get("value")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let section = operation
            .get("section")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let scope = if section.is_empty() {
            String::new()
        } else {
            format!(" [{section}]")
        };
        if value.is_empty()
        {
            println!("  {op}{scope} `{key}`");
        }
        else
        {
            println!("  {op}{scope} `{key}` = `{value}`");
        }
        return;
    }
    let match_text = operation
        .get("match")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let line = operation
        .get("line")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if line.is_empty()
    {
        println!("  {op} `{match_text}`");
    }
    else if match_text.is_empty()
    {
        println!("  {op} `{line}`");
    }
    else
    {
        println!("  {op} `{match_text}` -> `{line}`");
    }
}

fn handle_profile_unpatch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if target.is_none()
                {
                    target = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "profile-unpatch takes a profile and at most one target",
                    ));
                }
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-unpatch needs a profile name"))?;
    let removed = clear_profile_patches(&game_root, &profile, target.as_deref())?;
    println!("removed {removed} patch operation(s) from profile `{profile}`");
    return Ok(());
}

fn parse_load_order(value: &str) -> Result<i32, AppError>
{
    return match value.parse::<i32>()
    {
        Ok(order) => Ok(order),
        Err(_) => Err(usage_error("load order must be an integer")),
    };
}

fn handle_profile_remove_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return remove_mod_from_profile_json(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id });
}

fn handle_plan_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut check_identical = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--check-identical" => check_identical = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("plan-run takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = collect_run_plan_with_identity(
        &game_root,
        &profile,
        PlanDetail {
            check_identical,
            include_runtime: false,
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|err| AppError::Tool(format!("serialize run plan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", plan.profile);
    println!(
        "would copy: {} file(s), {} across {} root(s)",
        plan.files.total,
        human_bytes(plan.total_bytes),
        plan.roots.len()
    );
    if plan.files.skipped > 0 || plan.files.suppressed > 0
    {
        println!(
            "not copied: {} file(s) by skip_files pattern(s), {} by winner override(s)",
            plan.files.skipped, plan.files.suppressed
        );
    }
    if plan.files.runtime > 0 || plan.files.save > 0
    {
        println!(
            "not copied: {} runtime/bootstrap file(s) and {} save file(s) (a run never installs these; install the runtime layer explicitly)",
            plan.files.runtime, plan.files.save
        );
    }
    if plan.files.review_blocked > 0
    {
        println!(
            "not copied: {} file(s) from package(s) awaiting review; approve them or the run skips them",
            plan.files.review_blocked
        );
    }
    if plan.files.already_present > 0
    {
        println!(
            "already in place: {} file(s) from adopted identity root(s)",
            plan.files.already_present
        );
    }
    if plan.files.identical > 0
    {
        println!(
            "already identical on disk: {} file(s) (a run skips them)",
            plan.files.identical
        );
    }
    if plan.files.existing > 0
    {
        println!(
            "replaces {} existing destination file(s); the run backs them up first",
            plan.files.existing
        );
    }
    if !plan.option_choices.is_empty()
    {
        println!(
            "option groups offered by mods (content is included only when chosen at import):"
        );
        for (mod_id, options) in &plan.option_choices
        {
            println!("  {mod_id}: {}", options.join(", "));
        }
    }
    for root in &plan.roots
    {
        println!(
            "  [{}] {} -> {} ({}): {} file(s), {}{}",
            root.load_order,
            root.source,
            root.target,
            root.kind,
            root.files,
            human_bytes(root.bytes),
            if root.source_exists { "" } else { " [MISSING SOURCE]" }
        );
    }
    if !plan.overwrites.is_empty()
    {
        println!("overwritten destinations (later load order wins):");
        for target in plan.overwrites.iter().take(OVERWRITE_LIST_LIMIT)
        {
            println!("  {target}");
        }
        if plan.overwrites.len() > OVERWRITE_LIST_LIMIT
        {
            println!("  ... and {} more", plan.overwrites.len() - OVERWRITE_LIST_LIMIT);
        }
    }
    if !plan.missing_sources.is_empty()
    {
        println!("missing sources:");
        for source in &plan.missing_sources
        {
            println!("  {source}");
        }
    }
    return Ok(());
}

fn handle_prepare_run_command(mut arguments: Vec<String>) -> Result<(), AppError>
{
    // Profile is the first non-flag token; when omitted, use the active profile.
    // Materializing is the default; `--launch` opts into the managed run, which
    // waits for the game and rolls back automatically. `--no-modloader-profile`
    // keeps the files installed but skips the managed `-modprof` argument for
    // ModLoader versions/builds where it causes a launch failure.
    let mut save_overrides = SavePolicyOverrides::default();
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-root")
    {
        save_overrides.save_root = Some(PathBuf::from(value));
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-backup")
    {
        save_overrides.mode = Some(
            SaveBackupMode::from_name(&value)
                .ok_or_else(|| usage_error("--save-backup requires off|snapshot|prompt"))?,
        );
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-backup-dir")
    {
        save_overrides.backup_dir = Some(PathBuf::from(value));
    }
    if let Some(value) = extract_flag_value_from_arguments(&mut arguments, "--save-retention")
    {
        save_overrides.retention = Some(
            value
                .parse::<usize>()
                .map_err(|_| usage_error("--save-retention requires a positive integer"))?,
        );
    }
    let mut profile = None;
    let mut launch = false;
    let mut modloader_profile = true;
    let mut activate = false;
    let mut force = false;
    let mut json = false;
    let mut rest = Vec::new();
    for arg in arguments
    {
        match arg.as_str()
        {
            "--launch" => launch = true,
            "--no-launch" => launch = false,
            "--no-modloader-profile" => modloader_profile = false,
            "--activate" => activate = true,
            "--no-activate" => activate = false,
            "--force" => force = true,
            "--json" => json = true,
            "--no-save-backup" => save_overrides.mode = Some(SaveBackupMode::Off),
            _ if profile.is_none() && !arg.starts_with("--") => profile = Some(arg),
            _ => rest.push(arg),
        }
    }
    let game_root = parse_game_root_from_arguments(rest, default_game_root_path())?;
    let profile_name = match profile {
        Some(profile) => safe_name(&profile),
        None => read_active_profile(&game_root),
    };
    let policy = resolve_save_policy(&game_root, &profile_name, &save_overrides);
    // A single-player profile refuses a managed launch the game cannot verify as
    // offline, before anything is materialized.
    let offline_launch_args = if launch
    {
        let online_policy = profile_online_policy(&game_root, &profile_name)?;
        online_launch_gate(&game_root, &profile_name, online_policy)?
    }
    else
    {
        Vec::new()
    };
    // The snapshot is taken inside the run, after preflight and the launch
    // target pass but before materializing or starting the game: a refused run
    // takes none, and `--launch` cannot race the game's own save writes.
    let report: PrepareRunReport = prepare_run(
        &game_root,
        &profile_name,
        PrepareRunOptions {
            launch,
            modloader_profile,
            activate,
            force,
            save_policy: Some(policy),
            offline_launch_args,
        },
    )?;
    // prepare_run records the "prepared" deploy event itself, before a
    // launched run is rolled back.
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize prepare-run report: {err}")))?;
        println!("{text}");
    }
    return Ok(());
}

fn handle_profile_use_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_active_profile(&game_root, &safe_name(&name));
}

fn handle_profile_copy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let source = cursor.required("source profile name")?;
    let dest = cursor.required("destination profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return copy_profile(&game_root, ProfileCopyRequest { source_name: &safe_name(&source), dest_name: &safe_profile_name_warned(&dest) });
}

fn report_error(err: &AppError)
{
    // `AppError`'s Display already renders the full `context: cause` chain down to
    // the underlying OS error (see `AppError::Context`), so `{err}` prints the
    // whole story; the category only sets the prefix and any follow-up hint.
    match err.kind()
    {
        AppErrorKind::Usage => {
            log_error!("usage error: {err}");
            log_error!("run `sa-mod-manager help` for usage");
        }
        AppErrorKind::Tool => log_error!("tool error: {err}"),
        AppErrorKind::Io => log_error!("i/o error: {err}"),
    }
}

fn default_mod_roots() -> Vec<PathBuf>
{
    return crate::settings::default_mod_roots();
}

fn handle_report_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
    let mut output = None;
    let mut positionals: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positionals.push(other.to_string()),
        }
    }
    if positionals.len() > MAX_POSITIONALS
    {
        return Err(usage_error("report takes a subcommand and at most one profile"));
    }
    let subcommand = positionals
        .first()
        .cloned()
        .unwrap_or_else(|| "state".to_string());
    let profile = positionals.get(1).cloned();
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let text = match subcommand.as_str()
    {
        "state" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report state takes no profile"));
            }
            let report = collect_state_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?
            }
            else
            {
                render_state_report_markdown(&report)
            }
        }
        "provenance" =>
        {
            if profile.is_some()
            {
                return Err(usage_error("report provenance takes no profile"));
            }
            let report = collect_provenance_report(&game_root)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize provenance: {err}")))?
            }
            else
            {
                render_provenance_markdown(&report)
            }
        }
        "gate" =>
        {
            let profile_name = profile
                .map(|name| safe_name(&name))
                .unwrap_or_else(|| read_active_profile(&game_root));
            let report = collect_completion_gate(&game_root, &profile_name)?;
            if json
            {
                serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize completion gate: {err}")))?
            }
            else
            {
                render_completion_gate_markdown(&report)
            }
        }
        other => {
            return Err(AppError::Usage(format!(
                "unknown report subcommand `{other}`; expected state, provenance or gate"
            )));
        }
    };
    if let Some(path) = output
    {
        write_text_atomic(&path, &format!("{text}\n"))
            .with_context(|| format!("write report {}", path.display()))?;
        println!("report: {}", path.display());
        return Ok(());
    }
    println!("{text}");
    return Ok(());
}


/// List the runtime/bootstrap files a run will not copy, with their exact
/// source and destination, so the manual layer can be installed deliberately.
fn handle_bootstrap_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("bootstrap-plan takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = collect_bootstrap_plan(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&plan)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap plan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", plan.profile);
    println!(
        "{} runtime/bootstrap file(s): {} present ({} identical), {} missing",
        plan.files.len(),
        plan.present,
        plan.identical,
        plan.missing
    );
    for file in &plan.files
    {
        let state = if file.identical
        {
            "identical"
        }
        else if file.exists
        {
            "present, differs"
        }
        else
        {
            "missing"
        };
        let install_note = if file.installable
        {
            ""
        }
        else
        {
            " [not installed by bootstrap-install]"
        };
        println!(
            "  {}: {} [{state}] <- {} ({}){install_note}",
            file.mod_id, file.destination, file.source, file.reason
        );
    }
    return Ok(());
}
