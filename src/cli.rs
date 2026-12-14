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

    shell_arguments.extend(verbatim);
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
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
    // The plan describes what the install copies: the content of an archive
    // the package carries, not the carrier's own listing.
    let analyzed = analyze_package(&package_path, &options.game_root)?;
    let report = crate::parsing::deployed_package_report(
        analyzed,
        |unpacked| analyze_package(unpacked, &options.game_root),
    )?;
    if include_all_options.has_all_inclusions()
    {
        options.includes.extend(detected_option_sources(&report));
    }
    let mut preflight_overrides = Vec::new();
    check_review_required(
        report.shape,
        ForceMode::from_force(force),
        &package_path,
        &mut preflight_overrides,
    )?;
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

/// Refuse a package shape the policy holds for review, recording the --force override.
fn check_review_required(
    shape: Option<PackageShape>,
    force: ForceMode,
    package_path: &Path,
    preflight_overrides: &mut Vec<String>,
) -> Result<(), AppError>
{
    let Some(shape) = shape else {
        return Ok(());
    };
    if !shape.is_review_required()
    {
        return Ok(());
    }
    if !force.is_forced()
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
    return Ok(());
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

fn handle_config_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let include_all_options = arguments.iter().any(|arg| arg == "--all-options");
    arguments.retain(|arg| arg != "--all-options");
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let mut options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    // The config keeps no library source, so a run extracts the package and
    // the archive it carries; the roots must describe that content.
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
    return write_mod_config_json(&report, &plan);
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
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
            include_all_options: include_all_options.has_all_inclusions(),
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
        include_all_options: include_all_options.has_all_inclusions(),
    })?;
    begin_operation_execution(&options.game_root, &operation_id)?;
    let result = import_package_with_options_as(ImportRequest {
        package: &package_path,
        options: &options,
        include_all_options: include_all_options.has_all_inclusions(),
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
    let game_root = optional_game_root_from_cli_arguments(cursor)?;
    // A skeleton for a new profile; an existing profile is refused, never
    // overwritten with an empty one.
    return create_profile(&game_root, &name);
}

fn handle_profile_add_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let config = cursor.required("mod id or config path")?;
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

const PROFILE_DIFF_PROFILES: usize = 2;
fn handle_profile_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root: Option<PathBuf> = None;
    let mut names: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--game" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--game needs a path"))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => names.push(other.to_string()),
        }
    }
    if names.len() != PROFILE_DIFF_PROFILES
    {
        return Err(usage_error("profile-diff needs two profile names: <left> <right>"));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let left = safe_name(&names[0]);
    let right = safe_name(&names[1]);
    let report = crate::workspace::collect_profile_diff(&game_root, &left, &right)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("{}", crate::workspace::render_profile_diff(&report));
    return Ok(());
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

/// How a command presents its result: a JSON document, or the human default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ReportFormat
{
    Json,
    Human,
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
            "not copied: {} file(s) from package(s) awaiting review; a run refuses this profile until they are approved (`--force` runs it without them)",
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
                .map_err(|err| usage_error(&format!("--save-retention requires a positive integer: {err}")))?,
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
    // prepare_run records the "prepared" deploy event itself, before a
    // launched run is rolled back.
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
    let format = if json
    {
        ReportFormat::Json
    }
    else
    {
        ReportFormat::Human
    };
    print_prepare_run_report(&report, format)?;
    return Ok(());
}

/// Print the prepare-run report when the caller asked for JSON.
fn print_prepare_run_report(report: &PrepareRunReport, format: ReportFormat) -> Result<(), AppError>
{
    if format == ReportFormat::Human
    {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(report)
        .map_err(|err| AppError::Tool(format!("serialize prepare-run report: {err}")))?;
    println!("{text}");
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
/// Ends the manager's options: every word after it (a game's launch
/// arguments) is passed on as it is.
const END_OF_OPTIONS: &str = "--";

/// Remove and return the words from the first `--` on, `--` included, so no
/// option the manager reads anywhere on the line (`--game`, `--variant`,
/// `-v`) is taken from them.
fn split_verbatim_from_arguments(arguments: &mut Vec<String>) -> Vec<String>
{
    let start = arguments
        .iter()
        .position(|argument| argument == END_OF_OPTIONS)
        .unwrap_or(arguments.len());
    return arguments.split_off(start);
}

/// Whether a command's own words ask for its help; what follows `--` is the
/// game's, not the manager's.
fn should_arguments_request_help(arguments: &[String]) -> bool
{
    return arguments
        .iter()
        .take_while(|arg| *arg != END_OF_OPTIONS)
        .any(|arg| arg == HELP_FLAG || arg == HELP_SHORT_FLAG);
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
/// How many trailing log lines a report quotes.
const LOG_TAIL_LINES: usize = 40;


/// Whether a `profile-*`/`step-*` verb enables or clears its setting.
#[derive(Clone, Copy)]
enum Toggle
{
    Enable,
    Disable,
}

impl Toggle
{
    fn is_enabled(self) -> bool
    {
        return matches!(self, Toggle::Enable);
    }

    fn from_enabled(value: bool) -> Self
    {
        return if value { Toggle::Enable } else { Toggle::Disable };
    }
}

/// Whether a CLI report is printed for humans or as JSON.
#[derive(Clone, Copy)]
pub(crate) enum OutputMode
{
    Human,
    Json,
}

impl OutputMode
{
    pub(crate) fn is_json(self) -> bool
    {
        return matches!(self, OutputMode::Json);
    }

    fn from_json(value: bool) -> Self
    {
        return if value { OutputMode::Json } else { OutputMode::Human };
    }
}

fn handle_profile_ignore_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let ignore = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let file = cursor.required("file pattern")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_ignore_file(
        &game_root,
        &safe_name(&profile),
        &file,
        if ignore
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    );
}

fn handle_profile_skip_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let skip = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let file = cursor.required("file pattern")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_skip_file(
        &game_root,
        &safe_name(&profile),
        &file,
        if skip
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    );
}

fn handle_profile_save_policy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mut overrides = SavePolicyOverrides::default();
    let mut clear = false;
    let mut game_root = default_game_root_path();
    let mut rest = cursor.remaining().into_iter();
    while let Some(argument) = rest.next()
    {
        match argument.as_str()
        {
            "--mode" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--mode requires off|snapshot|prompt"))?;
                overrides.mode = Some(
                    SaveBackupMode::from_name(&value)
                        .ok_or_else(|| usage_error("--mode requires off|snapshot|prompt"))?,
                );
            }
            "--save-root" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--save-root requires a path"))?;
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--backup-dir requires a path"))?;
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--retention" => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error("--retention requires a count"))?;
                overrides.retention = Some(
                    value
                        .parse::<usize>()
                        .map_err(|err| usage_error(&format!("--retention requires a positive integer: {err}")))?,
                );
            }
            "--clear" => clear = true,
            GAME_FLAG => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    return persist_profile_save_policy(
        &game_root,
        &safe_name(&profile),
        &overrides,
        Toggle::from_enabled(clear),
    );
}

fn persist_profile_save_policy(
    game_root: &Path,
    profile: &str,
    overrides: &SavePolicyOverrides,
    clear: Toggle,
) -> Result<(), AppError>
{
    let clear = clear.is_enabled();
    let policy = if clear {
        SavePolicyOverrides::default()
    } else {
        overrides.clone()
    };
    set_profile_save_policy(game_root, profile, &policy)?;
    println!(
        "profile {profile} save policy {}",
        if clear { "cleared" } else { "saved" }
    );
    return Ok(());
}

fn handle_profile_winner_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let set = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let pattern = cursor.required("destination pattern")?;
    let winner = if set {
        Some(cursor.required("winning mod id")?)
    } else {
        None
    };
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_winner(
        &game_root,
        &safe_name(&profile),
        &pattern,
        winner.as_deref(),
    );
}

fn handle_step_choice_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let set = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let target = cursor.required("archive::destination target")?;
    let mod_id = if set {
        Some(cursor.required("mod id")?)
    } else {
        None
    };
    let game_root = game_root_from_cli_arguments(cursor)?;
    if let Some(mod_id) = mod_id
    {
        let choice = set_step_choice(&game_root, &profile, &target, &mod_id)?;
        println!(
            "profile {profile}: apply {} for {}",
            choice.chosen.unwrap_or_default(),
            choice.target
        );
        return Ok(());
    }
    let removed = clear_step_choice(&game_root, &profile, &target)?;
    println!("profile {profile}: cleared step choice for {removed}");
    return Ok(());
}

/// Suggest (and optionally record) a decision for every shared external-tool
/// target that has none: the provider latest in load order, the same rule a
/// file copy keeps. Preview by default; `--apply` writes the decisions.
fn handle_step_suggest_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let mut json = false;
    let mut apply = false;
    let mut game_root = default_game_root_path();
    let mut rest = cursor.remaining().into_iter();
    while let Some(argument) = rest.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            GAME_FLAG => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => return Err(usage_error(&format!("unexpected argument `{other}`"))),
        }
    }
    let report = suggest_step_choices(&game_root, &profile)?;
    if json
    {
        let applied = if apply
        {
            apply_step_suggestions(&game_root, &profile, &report.suggestions)?
        }
        else
        {
            0
        };
        let document = serde_json::json!({
            "profile": report.profile,
            "shared": report.shared,
            "undecided": report.undecided,
            "applied": applied,
            "suggestions": report.suggestions,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize step suggestions: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile {}: {} shared external-tool target(s), {} without a recorded decision",
        report.profile, report.shared, report.undecided
    );
    for suggestion in &report.suggestions
    {
        println!(
            "  {} -> {} (providers: {})",
            suggestion.target,
            suggestion.suggested,
            suggestion.providers.join(", ")
        );
    }
    if apply
    {
        let applied = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
        println!("applied {applied} decision(s)");
    }
    else if report.undecided > 0
    {
        println!("rerun with --apply to record these decisions");
    }
    return Ok(());
}

fn handle_profile_priority_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let folder = cursor.required("ModLoader folder")?;
    let value = cursor.required("priority number or off")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let priority = if value.eq_ignore_ascii_case("off")
        || value == "clear"
    {
        None
    }
    else
    {
        Some(
            value
                .parse::<i32>()
                .map_err(|err| usage_error(&format!("priority must be a number or `off`: {err}")))?,
        )
    };
    let profile = safe_name(&profile);
    let reach = set_profile_folder_priority(&game_root, &profile, &folder, priority)?;
    match (priority, reach)
    {
        (None, _) => println!("cleared the priority of `{folder}` in profile `{profile}`"),
        (Some(value), PinReach::Applies) => println!("pinned `{folder}` to {value} in profile `{profile}`"),
        (Some(_), PinReach::NoFolder(folders)) => log_warn!(
            "profile `{profile}` has no ModLoader folder `{folder}`; the pin is kept and applies once one of its mods provides it (its folders now: {})",
            if folders.is_empty() { "none".to_string() } else { folders.join(", ") }
        ),
    }
    return Ok(());
}

fn handle_profile_rename_command(arguments: Vec<String>) -> Result<(), AppError>
{
    use crate::workspace::ProfileRenameRequest;
    let mut cursor = CliArguments::new(arguments);
    let old_name = cursor.required("current profile name")?;
    let new_name = cursor.required("new profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return rename_profile(&game_root, ProfileRenameRequest { old_name: &safe_name(&old_name), new_name: &safe_profile_name_warned(&new_name) });
}

fn handle_profile_display_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut name: Option<String> = None;
    let mut title: Option<String> = None;
    let mut description: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--title" =>
            {
                title = Some(iter.next().ok_or_else(|| usage_error("--title needs text"))?);
            }
            "--description" =>
            {
                description =
                    Some(iter.next().ok_or_else(|| usage_error("--description needs text"))?);
            }
            "--clear" =>
            {
                title = Some(String::new());
                description = Some(String::new());
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if name.is_some()
                {
                    return Err(usage_error("profile-display takes one profile name"));
                }
                name = Some(other.to_string());
            }
        }
    }
    let name = name.ok_or_else(|| usage_error("profile-display needs a profile name"))?;
    let safe = safe_name(&name);
    if title.is_some() || description.is_some()
    {
        set_profile_display(&game_root, &safe, title.as_deref(), description.as_deref())?;
    }
    let display = read_profile_display(&game_root, &safe)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": safe,
            "title": display.title,
            "description": display.description,
        }))?;
    }
    else
    {
        println!("profile: {safe}");
        println!(
            "title: {}",
            display.title.as_deref().unwrap_or("(derived from id)")
        );
        if let Some(description) = display.description.as_deref()
        {
            println!("description: {description}");
        }
    }
    return Ok(());
}

fn handle_profile_delete_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return delete_profile(&game_root, &safe_name(&name));
}

fn handle_profile_args_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // `--game <path>` may lead, or end the command as it does every other
    // command; the profile name follows, and the remaining tokens are launch
    // arguments (so they may start with `-`). Taken as arguments, a trailing
    // `--game <path>` reached the game and left the default game's profile
    // edited. After `--` every token is the game's, `--game` included.
    let mut iter = arguments.into_iter();
    let mut game_root = default_game_root_path();
    let mut next = iter.next();
    if next.as_deref() == Some(GAME_FLAG)
    {
        let value = iter
            .next()
            .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
        game_root = PathBuf::from(value);
        next = iter.next();
    }
    let profile = next.ok_or_else(|| usage_error("missing profile name"))?;
    let mut launch_args: Vec<String> = Vec::new();
    let mut verbatim: Vec<String> = Vec::new();
    let mut after_separator = false;
    for token in iter
    {
        if after_separator
        {
            verbatim.push(token);
        }
        else if token == END_OF_OPTIONS
        {
            after_separator = true;
        }
        else
        {
            launch_args.push(token);
        }
    }
    let trailing_game = match launch_args.as_slice()
    {
        [.., flag, path] if flag.as_str() == GAME_FLAG => Some(PathBuf::from(path)),
        [.., flag] if flag.as_str() == GAME_FLAG => return Err(usage_error(GAME_FLAG_REQUIRES_PATH)),
        _ => None,
    };
    if let Some(path) = trailing_game
    {
        game_root = path;
        launch_args.pop();
        launch_args.pop();
    }
    launch_args.extend(verbatim);
    return set_profile_launch_args(&game_root, &safe_name(&profile), launch_args);
}

/// Bind a profile to a launch variant; `none` clears it back to the install
/// default. Launch order: `--variant` > profile variant > install default.
fn handle_profile_variant_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let variant = cursor.required("variant id (or none to clear)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let variant = if variant.eq_ignore_ascii_case("none")
    {
        None
    }
    else
    {
        Some(variant)
    };
    return set_profile_variant(&game_root, &safe_name(&profile), variant);
}

/// Set or clear the launcher executable a profile prefers under the install
/// root (for example `PlayGTAIV.exe`).
fn handle_profile_launcher_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let launcher = cursor.required("launcher executable (or none to clear)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let launcher = if launcher.eq_ignore_ascii_case("none")
    {
        None
    }
    else
    {
        Some(launcher)
    };
    return set_profile_launch_executable(&game_root, &safe_name(&profile), launcher);
}

fn handle_profile_online_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut arguments = arguments;
    let acknowledge = arguments.iter().any(|argument| argument == "--acknowledge");
    arguments.retain(|argument| argument != "--acknowledge");
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let policy_name = cursor.required("single-player, online or unspecified")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let policy =
        OnlinePolicy::from_name(&policy_name).ok_or_else(|| {
            usage_error("policy must be single-player, online or unspecified")
        })?;
    set_profile_online_policy(&game_root, &safe_name(&profile), policy)?;
    if acknowledge
    {
        set_profile_online_risk_acknowledged(
            &game_root,
            &safe_name(&profile),
            if policy == OnlinePolicy::Online
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )?;
    }
    return Ok(());
}

fn handle_profile_root_command(arguments: Vec<String>) -> Result<(), AppError>
{    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let source = cursor.required("install root source")?;
    let state = cursor.required("on or off")?;
    let enabled = parse_on_off(&state)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let mod_id = safe_name(&mod_id);
    let selector = ProfileRootSelector {
        profile_name: &profile_name,
        mod_id: &mod_id,
        source: &source,
    };
    return set_profile_root_override(&game_root, selector, ProfileRootEnabledState::from_bool(enabled));
}

fn parse_on_off(value: &str) -> Result<bool, AppError>
{
    return match value.to_ascii_lowercase().as_str()
    {
        "on" | "true" | "enable" | "enabled" | "yes" => Ok(true),
        "off" | "false" | "disable" | "disabled" | "no" => Ok(false),
        _ => Err(usage_error("expected on or off")),
    };
}

fn handle_profile_root_target_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let source = cursor.required("install root source")?;
    let target = cursor.required("target path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let mod_id = safe_name(&mod_id);
    let selector = ProfileRootSelector {
        profile_name: &profile_name,
        mod_id: &mod_id,
        source: &source,
    };
    return set_profile_root_target(&game_root, selector, &target);
}

fn handle_cleanup_run_command(mut arguments: Vec<String>) -> Result<(), AppError>
{
    let keep_modloader_ini = arguments.iter().any(|argument| argument == "--keep-ini");
    arguments.retain(|argument| argument != "--keep-ini");
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required("journal path")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    // Hold the run lock through cleanup so a concurrent prepare-run cannot start
    // while files/journal entries are being removed.
    let _run_lock = acquire_run_lock(&game_root)?;
    if let Err(err) = observe_saves_for_journal(&game_root, &journal_path)
    {
        log_warn!("could not record save provenance (continuing): {err}");
    }
    let result = rollback_journal_with_options(
        &journal_path,
        &game_root,
        RollbackOptions {
            keep_modloader_ini,
            ..RollbackOptions::for_cleanup(&journal_path)
        },
    );
    if result.is_ok()
    {
        // Successful cleanup is the safe point to prune old transaction state.
        match run_gc(&game_root, DEFAULT_GC_KEEP, DryRun::Apply)
        {
            Ok(report) if !report.is_empty() => log_info!("pruned old runs: {}", report.summary()),
            Ok(_) => {}
            Err(err) => log_warn!("could not prune old runs: {err}"),
        }
    }
    return result;
}

fn handle_extract_stage_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let package = cursor.required("package path")?;
    let options = options_from_cli_arguments(cursor)?;
    let package_path = PathBuf::from(package);
    return extract_to_staging(&package_path, &options.game_root);
}

fn options_from_cli_arguments(cursor: CliArguments) -> Result<CommandOptions, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_options_from_arguments(remaining_arguments, fallback_game_root);
}

fn parse_options_from_arguments(
    args: Vec<String>,
    fallback_game_root: PathBuf,
) -> Result<CommandOptions, AppError>
{
    let mut options = CommandOptions {
        game_root: fallback_game_root,
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next()
    {
        apply_option_argument(&mut options, &mut iter, &arg)?;
    }

    return Ok(options);
}

fn apply_option_argument(
    options: &mut CommandOptions,
    iter: &mut impl Iterator<Item = String>,
    arg: &str,
) -> Result<(), AppError>
{
    match arg
    {
        GAME_FLAG => {
            let value = next_option_value(iter, GAME_FLAG_REQUIRES_PATH)?;
            options.game_root = PathBuf::from(value);
        }
        PROFILE_FLAG => {
            let value = next_option_value(iter, PROFILE_FLAG_REQUIRES_NAME)?;
            options.profile = safe_name(&value);
        }
        INCLUDE_FLAG => {
            let value = next_option_value(iter, INCLUDE_FLAG_REQUIRES_SOURCE_ROOT)?;
            let source_root = normalize_path(&value);
            options.includes.insert(source_root);
        }
        EXCLUDE_FLAG => {
            let value = next_option_value(iter, EXCLUDE_FLAG_REQUIRES_SOURCE_ROOT)?;
            let source_root = normalize_path(&value);
            options.excludes.insert(source_root);
        }
        MANIFEST_FLAG => options.write_manifest = true,
        other => {
            let message = format!("unexpected argument `{other}`");
            return Err(AppError::Usage(message));
        }
    }
    return Ok(());
}

fn next_option_value(
    iter: &mut impl Iterator<Item = String>,
    missing_message: &str,
) -> Result<String, AppError>
{
    return match iter.next()
    {
        Some(value) => Ok(value),
        None => Err(usage_error(missing_message)),
    };
}

fn handle_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return rollback_from_arguments(arguments, "journal path");
}

fn handle_recover_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    match recover_interrupted_install(&game_root)?
    {
        Some(txid) => println!("recovered interrupted install {txid}: game folder restored"),
        None => println!(
            "no interrupted install to recover under {}",
            game_root.display()
        ),
    }
    for report in recover_save_sessions(&game_root)?
    {
        println!(
            "recovered save session {} (set {}, captured {}{})",
            report.session_id,
            report.save_set,
            report
                .recovered_revision
                .as_deref()
                .unwrap_or("no new revision"),
            if report.live_restored {
                ", live saves restored"
            } else {
                ""
            }
        );
        for note in report.notes
        {
            println!("  note: {note}");
        }
    }
    return Ok(());
}

fn handle_init_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return init_state(&game_root);
}

fn handle_profile_export_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a path"))?,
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
                    return Err(usage_error("profile-export takes one profile name"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-export needs a profile name"))?;
    let export = export_profile_bundle(&game_root, &profile, output.as_deref())?;
    println!("profile bundle: {}", export.path);
    println!("mods           : {}", export.mods);
    return Ok(());
}

fn handle_profile_import_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut bundle: Option<String> = None;
    let mut name: Option<String> = None;
    let mut activate = false;
    let mut force = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--name" => {
                name = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--name requires a profile name"))?,
                );
            }
            "--activate" => activate = true,
            "--force" => force = true,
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
                if bundle.is_some()
                {
                    return Err(usage_error("profile-import takes one bundle path"));
                }
                bundle = Some(other.to_string());
            }
        }
    }
    let bundle = bundle.ok_or_else(|| usage_error("profile-import needs a bundle path"))?;
    let _run_lock = acquire_run_lock(&game_root)?;
    let result = import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: Path::new(&bundle),
        name_override: name.as_deref(),
        force,
        activate,
    })?;
    println!("profile: {}", result.profile);
    println!(
        "imported mods: {}, kept existing: {}, in-place sources kept: {}, missing library source: {}",
        result.imported_mods,
        result.kept_existing,
        result.in_place_sources,
        result.missing_library.len()
    );
    for id in &result.missing_library
    {
        println!("  re-import source for: {id}");
    }
    if !result.content_mismatches.is_empty()
    {
        println!(
            "warning: {} mod source(s) differ from the bundle's recorded tree hash; the profile \
             imports, but not the exact environment the bundle describes:",
            result.content_mismatches.len()
        );
        for id in &result.content_mismatches
        {
            println!("  content mismatch: {id}");
        }
    }
    if let Some(launcher) = &result.dropped_launcher
    {
        println!(
            "warning: the bundle names a launcher outside the game folder ({launcher}); it was not \
             imported, so the game's own executable starts. Set a launcher yourself if you need one."
        );
    }
    if !result.dropped_save_folders.is_empty()
    {
        println!(
            "note: the bundle's save folder settings name folders on the exporter's machine ({}); \
             they were not imported, so this install's own save folder is used.",
            result.dropped_save_folders.join(", ")
        );
    }
    if activate
    {
        println!("active profile: {}", result.profile);
    }
    return Ok(());
}

fn handle_config_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().unwrap_or_else(|| "show".to_string());
    if subcommand == "set"
    {
        let key = iter
            .next()
            .ok_or_else(|| usage_error("config set needs a key"))?;
        let raw = iter
            .next()
            .ok_or_else(|| usage_error("config set needs a value"))?;
        let value = match raw.as_str()
        {
            "true" => serde_json::Value::Bool(true),
            "false" => serde_json::Value::Bool(false),
            other => match other.parse::<i64>()
            {
                Ok(number) => serde_json::json!(number),
                Err(_) => serde_json::Value::String(other.to_string()),
            },
        };
        let mut updates = serde_json::Map::new();
        updates.insert(key, value);
        let path = update_user_config(serde_json::Value::Object(updates))?;
        println!("updated config: {}", path.display());
        return Ok(());
    }
    if subcommand != "show"
    {
        return Err(usage_error(&format!(
            "unknown config subcommand `{subcommand}`; expected `show` or `set`"
        )));
    }
    let json = iter.any(|argument| argument == "--json");
    let summary = config_summary();
    if json
    {
        let text = serde_json::to_string_pretty(&summary)
            .map_err(|err| AppError::Tool(format!("serialize config: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let object = summary
        .as_object()
        .ok_or_else(|| AppError::Tool("config summary is not an object".to_string()))?;
    for (key, value) in object
    {
        let rendered = match value
        {
            serde_json::Value::Null => "(unset)".to_string(),
            serde_json::Value::String(text) => text.clone(),
            other => other.to_string(),
        };
        println!("{key:24} {rendered}");
    }
    return Ok(());
}

fn handle_config_init_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut force = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--force" => force = true,
            other => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let path = write_example_config(force)?;
    println!("wrote example config: {}", path.display());
    println!(
        "edit it to set game root, mod roots, 7-Zip path, detection rules, readme thresholds, watch interval, modloader prefix, infrastructure checks, launch defaults, log level, and default profile"
    );
    return Ok(());
}

fn handle_profiles_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return list_profiles(&game_root);
}

fn handle_profile_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor)?;
    return create_profile(&game_root, &safe_profile_name_warned(&name));
}

fn optional_game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    return optional_game_root_from_raw_arguments(remaining_arguments);
}

/// Normalize a name and warn (to stderr/log) if it had to be rewritten, so a CLI
/// user is told when e.g. `My Profile!` becomes `my_profile`.
fn safe_profile_name_warned(input: &str) -> String
{
    let result = safe_profile_name(input);
    let safe = result.name;
    let note = result.note;
    if let Some(note) = note
    {
        log_warn!("{note}");
    }
    return safe;
}

fn handle_profile_all_off_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Disabled);
}
fn handle_profile_all_on_command(arguments: Vec<String>) -> Result<(), AppError>
{
    return set_all_profile_mods_from_cli_arguments(arguments, ProfileModActivation::Enabled);
}

fn handle_game_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Only the `version` subcommand is consumed here: any other first
    // argument is the game folder (`game <game-root>`) and must reach the
    // game-root parser, not be dropped while it is checked.
    if arguments.first().map(String::as_str) == Some("version")
    {
        return handle_game_version_command(arguments.into_iter().skip(1).collect());
    }
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    return inspect_game(&game_root);
}

fn handle_logs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments)?;
    let log_path = state_directory(&game_root)
        .join("logs")
        .join("sa-mod-manager.log");
    println!("log: {}", log_path.display());
    match fs::read_to_string(&log_path)
    {
        Ok(text) => print_log_tail(&text),
        Err(_) => println!("(no diagnostics logged yet for this game folder)"),
    }
    return Ok(());
}

fn print_log_tail(text: &str)
{
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(LOG_TAIL_LINES);
    if start > 0
    {
        println!("... ({} earlier lines)", start);
    }
    for line in &lines[start..]
    {
        println!("{line}");
    }
}

pub(crate) fn usage_error(message: &str) -> AppError
{
    let owned_message = message.to_owned();
    return AppError::Usage(owned_message);
}

fn set_profile_activation_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let mod_id = cursor.required("mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let profile_name = safe_name(&profile);
    let safe_mod_id = safe_name(&mod_id);
    return set_profile_mod_activation(&game_root, ProfileModSelection { profile_name: &profile_name, mod_id: &safe_mod_id }, activation);
}

fn print_usage()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
    println!();
    print_command_usage();
    print_plan_option_usage();
    print_global_option_usage();
    print_default_usage();
}

fn print_global_option_usage()
{
    println!("Global options (any position):");
    println!("  -v, --verbose                    More diagnostics (repeat/-vv for trace)");
    println!("  -q, --quiet                      Fewer diagnostics (-qq for errors only)");
    println!("  -h, --help                       Show this help");
    println!("  -V, --version                    Print the version and exit");
    println!(
        "  --config <path>                  Use this config file (overrides SA_MOD_MANAGER_CONFIG)"
    );
    println!(
        "  --7z <path>                      Use this 7-Zip executable (overrides SA_MOD_MANAGER_7Z)"
    );
    println!(
        "  --mod-roots <a;b>                Scan roots (overrides SA_MOD_MANAGER_MOD_ROOTS); path-separated"
    );
    println!(
        "  --install <id|path>              Operate on a registered game instance, or a direct install path"
    );
    println!(
        "  --variant <id>                   Launch variant inside the install (e.g. iv-ce, eflc)"
    );
    println!(
        "  --launcher <exe|path>            Preferred launcher under the install root (e.g. PlayGTAIV.exe)"
    );
    println!(
        "  --password-file <path>           Read an archive password from a file (preferred)"
    );
    println!(
        "  --password-env <VAR>             Read an archive password from an environment variable"
    );
    println!(
        "  --password <value>               Archive password (visible in the process list; prefer the file/env forms)"
    );
    println!("  Diagnostics also append to <game-root>/.sa-mod-manager/logs/sa-mod-manager.log");
    println!();
}

fn print_version()
{
    println!("sa-mod-manager {}", env!("CARGO_PKG_VERSION"));
}

fn rollback_from_arguments(arguments: Vec<String>, label: &str) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required(label)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    // Like `cleanup-run`: a live run or a prepare owns the game folder until
    // it releases the run lock.
    let _run_lock = acquire_run_lock(&game_root)?;
    return rollback_journal(&journal_path, &game_root);
}

fn handle_foreign_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("foreign needs a subcommand: scan, state or diff"))?;
    let mut json = false;
    let mut apply = false;
    let mut path: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("foreign takes one path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let Some(path) = path else {
        return Err(usage_error(
            "foreign scan needs a folder of archives; state/diff need an installed.ini",
        ));
    };
    return match subcommand.as_str()
    {
        "scan" => foreign_scan_report(&path, OutputMode::from_json(json)),
        "state" => foreign_state_report(&path, OutputMode::from_json(json)),
        "diff" =>
        {
            let diff = diff_foreign_state(
                &path,
                game_root.as_deref(),
                profile.as_deref(),
            )?;
            foreign_diff_report(&diff, OutputMode::from_json(json))
        }
        "apply" =>
        {
            let request = ForeignApplyRequest {
                path: path.clone(),
                game_root,
                profile,
                apply,
                json,
            };
            foreign_apply_command(request)
        }
        other => Err(AppError::Usage(format!(
            "unknown foreign subcommand `{other}`; expected scan, state, diff or apply"
        ))),
    };
}

fn foreign_apply_command(request: ForeignApplyRequest) -> Result<(), AppError>
{
    let game_root = request
        .game_root
        .unwrap_or_else(default_game_root_path);
    let profile = request
        .profile
        .unwrap_or_else(|| read_active_profile(&game_root));
    let report = activate_profile_from_foreign(
        &game_root,
        &profile,
        &request.path,
        if request.apply
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    return foreign_apply_report(&report, OutputMode::from_json(request.json));
}

struct CliArguments
{
    values: VecDeque<String>,
}

impl CliArguments
{
    fn new(values: Vec<String>) -> Self
    {
        let values = VecDeque::from(values);
        return Self { values };
    }

    fn required(&mut self, label: &str) -> Result<String, AppError>
    {
        return match self.values.pop_front()
        {
            Some(value) => Ok(value),
            None => {
                let message = format!("missing {label}");
                Err(AppError::Usage(message))
            }
        };
    }

    fn next_optional(&mut self) -> Option<String>
    {
        return self.values.pop_front();
    }

    fn remaining(self) -> Vec<String>
    {
        return self.values.into_iter().collect();
    }
}

fn foreign_apply_report(
    report: &ForeignActivationReport,
    json: OutputMode,
) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize foreign apply: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let suffix = if report.applied
    {
        "; activation written"
    }
    else if report.activated > 0
    {
        " (preview; pass --apply to enable)"
    }
    else
    {
        ""
    };
    println!(
        "profile {}: {} foreign mod(s), {} matched, {} activated, {} already enabled{}",
        report.profile,
        report.foreign_mods,
        report.matched.len(),
        report.activated,
        report.already_enabled,
        suffix
    );
    for name in &report.unmatched
    {
        println!("  unmatched: {name}");
    }
    return Ok(());
}

fn set_all_profile_mods_from_cli_arguments(
    arguments: Vec<String>,
    activation: ProfileModActivation,
) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_all_profile_mods(&game_root, &safe_name(&profile), activation);
}

fn game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_game_root_from_arguments(remaining_arguments, fallback_game_root);
}

/// The game folder a command takes with or without `--game`. A `--game` value
/// was already resolved and checked on the way in; a folder given bare is
/// resolved and checked here the same way.
fn optional_game_root_from_raw_arguments(arguments: Vec<String>) -> Result<PathBuf, AppError>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG => Ok(cursor
            .next_optional()
            .map(PathBuf::from)
            .unwrap_or_else(default_game_root_path)),
        Some(path) => existing_game_root(&path),
        None => Ok(default_game_root_path()),
    };
}

struct ForeignApplyRequest
{
    path: PathBuf,
    game_root: Option<PathBuf>,
    profile: Option<String>,
    apply: bool,
    json: bool,
}

fn default_game_root_path() -> PathBuf
{
    return crate::settings::default_game_root();
}

fn parse_game_root_from_arguments(
    args: Vec<String>,
    fallback: PathBuf,
) -> Result<PathBuf, AppError>
{
    let mut game_root = fallback;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next()
    {
        match arg.as_str()
        {
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other => {
                let message = format!("unexpected argument `{other}`");
                return Err(AppError::Usage(message));
            }
        }
    }
    return Ok(game_root);
}

#[cfg(test)]
mod rollback_command_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn rollback_waits_for_a_live_run()
    {
        // A managed launch holds the run lock while the game runs, and
        // `cleanup-run` takes it. `rollback` restored a journal's files
        // without it, under the running game or between a prepare's backups
        // and its copies.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-rollback-locked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let journals = state_directory(&root).join("journals");
        fs::create_dir_all(&journals).fixture("create fixture");
        let added = root.join("added.txt");
        fs::write(&added, "installed").fixture("write fixture");
        let journal = journals.join("install-locked.journal");
        fs::write(&journal, format!("version=1\nnew={}\n", escape_value(&added.display().to_string())))
            .fixture("write journal");
        let arguments = vec![
            journal.display().to_string(),
            GAME_FLAG.to_string(),
            root.display().to_string(),
        ];

        let live_run = acquire_run_lock(&root).fixture("a run is live");
        let refused = handle_rollback_command(arguments.clone());
        assert!(refused.is_err(), "rollback waits for the live run");
        assert!(added.exists(), "the game folder is untouched");
        drop(live_run);

        handle_rollback_command(arguments).fixture("rollback once the run ends");
        assert!(!added.exists(), "the journal's file is taken back");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

fn foreign_scan_report(directory: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let archives = scan_foreign_archives(directory)?;
    if json
    {
        let text = serde_json::to_string_pretty(&archives)
            .map_err(|err| AppError::Tool(format!("serialize foreign scan: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "{} archive(s) in {}",
        archives.len(),
        directory.display()
    );
    for archive in &archives
    {
        let name = Path::new(&archive.path)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if let Some(error) = &archive.error
        {
            println!("  {name}: error: {error}");
            continue;
        }
        let metadata = archive
            .metadata
            .iter()
            .find(|metadata| metadata.name.is_some())
            .map(|metadata| {
                format!(
                    " [{}: {}]",
                    metadata.format,
                    metadata.name.as_deref().unwrap_or("")
                )
            })
            .unwrap_or_default();
        println!(
            "  {name}: {} entries, shape {}{metadata}",
            archive.entries,
            archive.shape.as_deref().unwrap_or("unknown")
        );
    }
    return Ok(());
}

fn foreign_state_report(path: &Path, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    let mods = read_installed_ini(path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize foreign state: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} installed mod(s) in {}", mods.len(), path.display());
    for installed in &mods
    {
        let name = installed.name.as_deref().unwrap_or(&installed.section);
        let install_type = installed
            .install_type
            .as_deref()
            .map(|install_type| format!(" [{install_type}]"))
            .unwrap_or_default();
        println!(
            "  {name}: {} file(s){install_type}",
            installed.files.len()
        );
    }
    return Ok(());
}

/// How many differing paths the text report shows before summarizing.
const FOREIGN_DIFF_SAMPLE: usize = 20;

fn foreign_diff_report(diff: &ForeignStateDiff, json: OutputMode) -> Result<(), AppError>
{
    let json = json.is_json();
    if json
    {
        let text = serde_json::to_string_pretty(diff)
            .map_err(|err| AppError::Tool(format!("serialize foreign diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "installed files: {}; plan targets: {}",
        diff.installed_files, diff.plan_targets
    );
    if diff.profile.is_empty()
    {
        println!("(no --profile given: every installed file is reported as only-installed)");
    }
    print_foreign_paths("only installed", &diff.only_installed);
    print_foreign_paths("only plan", &diff.only_plan);
    return Ok(());
}

fn print_foreign_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(FOREIGN_DIFF_SAMPLE)
    {
        println!("  {label}: {path}");
    }
    if paths.len() > FOREIGN_DIFF_SAMPLE
    {
        println!(
            "  {label}: … and {} more",
            paths.len() - FOREIGN_DIFF_SAMPLE
        );
    }
}


/// Print or serialize the per-game Special K log inventory.
fn special_k_logs_report(
    json: OutputMode,
    special_k_root: &Path,
    instances: &[SteamInstanceNames],
) -> Result<(), AppError>
{
    let games = collect_special_k_logs(special_k_root, instances)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&games)
            .map_err(|err| AppError::Tool(format!("serialize Special K logs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_logs(&games));
    return Ok(());
}


/// Write a read-only support bundle: state, doctor, environment, log tail.
fn handle_support_bundle_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a folder"))?;
                output = Some(PathBuf::from(value));
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => return Err(usage_error(&format!("unexpected argument `{other}`"))),
        }
    }
    let Some(output) = output
    else
    {
        return Err(usage_error("support-bundle needs --output <folder>"));
    };
    let report = write_support_bundle(&game_root, &output)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize support bundle: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("support bundle: {}", report.output);
    for file in &report.files
    {
        println!("  {file}");
    }
    return Ok(());
}

/// Print or serialize Steam app/manifest state for registered installs.
fn steam_status_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    if roots.is_empty()
    {
        return Err(no_instances_error());
    }
    let statuses = collect_steam_status(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&statuses)
            .map_err(|err| AppError::Tool(format!("serialize steam status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_status(&statuses));
    return Ok(());
}

/// Whether a selector is a bare numeric Steam app id.
fn is_app_id_shaped(selector: &str) -> bool
{
    return selector
        .chars()
        .all(|character| character.is_ascii_digit());
}


/// Which way a bootstrap command runs.
#[derive(Clone, Copy)]
enum BootstrapAction
{
    Install,
    Uninstall,
}

impl BootstrapAction
{
    fn is_uninstall(self) -> bool
    {
        return matches!(self, BootstrapAction::Uninstall);
    }
}

/// Install or uninstall one mod's bootstrap roots as a reversible runtime
/// layer. Individual runtime files inside ordinary roots are not installed
/// here; this command is for a provider the user chose.
fn handle_bootstrap_install_command(
    arguments: Vec<String>,
    action: BootstrapAction,
) -> Result<(), AppError>
{
    let uninstall = action.is_uninstall();
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut mod_id: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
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
                if mod_id.is_some()
                {
                    return Err(usage_error("bootstrap install takes one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let Some(mod_id) = mod_id
    else
    {
        return Err(usage_error("bootstrap-install needs a mod id"));
    };
    let report = if uninstall
    {
        uninstall_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    }
    else
    {
        install_bootstrap(&game_root, &mod_id, DryRun::from_dry_run(dry_run))?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap install: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let verb = if uninstall { "uninstall" } else { "install" };
    let suffix = if report.dry_run { " (dry run)" } else { "" };
    println!(
        "bootstrap {verb} `{}`{suffix}: {} action(s)",
        report.mod_id,
        report.actions.len()
    );
    for action in &report.actions
    {
        let backup = action
            .backup
            .as_deref()
            .map(|backup| format!(" (backup {backup})"))
            .unwrap_or_default();
        println!("  {}: {}{backup}", action.action, action.destination);
    }
    for skipped in &report.skipped
    {
        println!("  skipped (game executable): {skipped}");
    }
    return Ok(());
}

/// Report the health of recorded bootstrap installs: whether each file still
/// matches what the install wrote, is missing, or was changed by something else.
fn handle_bootstrap_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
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
            other =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let installs = collect_bootstrap_installs(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} bootstrap install(s)", installs.len());
    for install in &installs
    {
        println!(
            "  {}: {} file(s), installed unix {}, {} changed, {} missing",
            install.mod_id,
            install.files.len(),
            install.installed_unix,
            install.changed,
            install.missing
        );
        for file in &install.files
        {
            println!("    {}: {}", file.state, file.destination);
        }
    }
    return Ok(());
}
#[cfg(test)]
mod positional_game_root_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn a_game_folder_given_without_the_flag_is_resolved_like_one_given_with_it()
    {
        // `recover`, `init`, `profiles`, `game` and `logs` take the game folder
        // with or without `--game`, but only a `--game` value was resolved to
        // the install's own root. Typed bare, `"F:\Games\GTA SA\"` arrived as
        // `F:\Games\GTA SA"`, and `recover` reported nothing to recover in a
        // folder that does not exist.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-positional-game-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let typed = format!("{}\"", root.display());

        assert_eq!(optional_game_root_from_raw_arguments(vec![typed]).fixture("resolve"), root);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_game_folder_given_without_the_flag_that_does_not_exist_is_refused()
    {
        // A `--game` folder that does not exist is refused: a command made it,
        // with a state folder and records no game reads. One typed bare was
        // not: `profile-new probe C:\\typo` created the folder, a state folder
        // and the profile in it.
        let missing = env::temp_dir().join(format!(
            "sa-mod-manager-positional-missing-{}-{}",
            std::process::id(),
            unix_now()
        ));

        let result = handle_profile_new_command(vec!["probe".to_string(), missing.display().to_string()]);

        assert!(result.is_err(), "a folder that does not exist is refused");
        assert!(!missing.exists(), "and nothing is created there");
    }
}
/// These verbs take at least a set and a revision.
const MIN_POSITIONALS: usize = 2;

/// Single source of truth for the command list. Both the full usage screen and
/// per-command help (`help <cmd>`, `<cmd> --help`) render from this, so there is
/// no second table to keep in sync.
const COMMAND_USAGE_LINES: &[&str] = &[
    "  ui [game-root]                   Open the desktop manager UI",
    "  config-init [--force]           Write an example user config; refuses to replace an existing one without --force",
    "  config show|set <key> <value> [--json]   Show the effective config or persist one top-level key (for example `config set allow_cloud_saves true`)",
    "  game [game-root]                 Inspect installed GTA SA mod infrastructure",
    "  doctor [--json] [--strict] [--show-suppressed] [--fix] [--game]  Diagnose the installed game and manager state; --fix applies safe journaled fixes",
    "  gc [--keep N] [--max-bytes 20gb] [--max-age-days N] [--permanent] [--dry-run] [--json]   Prune old runs; trashed state is restorable",
    "  modloader prune [--dry-run]      Journaled cleanup of stale [Profiles.SAMM_*] sections",
    "  baseline [create|diff] [--json]   Snapshot or verify vanilla game files (exe/data/models/text)",
    "  trash [list|restore <batch>|empty --yes]   Inspect, restore, or permanently clear trashed state",
    "  wrap export <mod-id> [--output path]   Package an imported mod as a .wrap with its install roots",
    "  mod list [--json]                List imported mods, shapes, reviews and profile membership",
    "  mod info <id> [--json]           Show one imported mod's config, roots and import size",
    "  vortex status|list|import [--game path] [--vortex-game ID] [--match TEXT] [--extensions] [--dry-run] [--no-metadata] [--json]   List Vortex downloads and import their archives, using the filename's name/version/Nexus id",
    "  emulator status|register|launch [--id ID] [--core CORE] [--executable PATH] [--arg ARG]... [--profile ID] [--dry-run] [--json]   Register a validated emulator state launcher and start it for a PCSX2/other state",
    "  mod display show <id>|set <id>|backfill [--network] [--json]   Show, override or backfill hosted/local names, summaries, descriptions and thumbnails",
    "  mod refresh-metadata <id>|--all [--no-network] [--force] [--json]   Refresh presentation metadata from the package/readme and confirmed hosted sources",
    "  mod version <id> [--set VERSION] [--scheme numeric|semver|calver|build-id|manual|unknown] [--json]   Show or set the release version used by update checks",
    "  mod versions <id> [--json]       List captured rollback versions",
    "  mod rollback <id> [--to key] [--yes] [--json]   Restore a captured version (captures the current one first)",
    "  update check [--mod id] [--json]   Check confirmed update sources (or one mod) and report available updates",
    "  update status [--json]           Show the cached update-check results without querying providers",
    "  update providers [--json]        List update providers and their capabilities (direct download, credential, conditional GET)",
    "  update source <id> [--kind manual|nexus|github|page] [--url URL] [--latest VERSION] [--nexus-game DOMAIN] [--nexus-id N] [--github owner/repo] [--tag PATTERN] [--asset PATTERN] [--pattern TEXT] [--policy auto|notify|pinned|manual] [--clear] [--json]   Set a mod's update source",
    "  update detect <id>|--all [--write] [--json]   Find Nexus/GitHub update sources in a mod's readme; --write stores them unconfirmed",
    "  update confirm <id>|--all [--json]   Confirm a stored update source so checks may query it",
    "  update plan [profile] [--mod id] [--exclude id]... [--no-dependencies] [--profile-only] [--json]   Build a reviewable update plan from confirmed sources",
    "  update all [profile] [--scope imported|profile] [--archive id=path]... [--yes] [--dry-run] [--stop-on-error|--continue-on-error] [--json]   Check, plan and apply every available update",
    "  update apply <plan-id> --yes [--operation op-id] [--archive id=path]... [--no-redeploy] [--stop-on-error|--continue-on-error] [--json]   Apply local archives under existing mod ids and record a batch; --operation requires a typed authorization and records execution/verification",
    "  operation propose-update <plan-id> [--json]   Create a typed proposal with an authorization digest over the exact plan",
    "  operation propose-import <package> [--as-id ID] [--all-options] [--json]   Create a typed library-import proposal bound to the package identity and analyzed plan",
    "  operation propose-deploy <package> [--all-options] [--json]   Create a typed permanent-deployment proposal bound to the package identity and analyzed plan",
    "  operation propose-patch <profile> <target> --file <patch.json> [--json]   Propose validated profile line/key patches with a preview and digest",
    "  operation apply-patch <op-id> [--json]   Apply an authorized patch proposal and verify the written profile",
    "  operation list [--json]   List recorded operations, newest first, with states and authorization digests",
    "  operation propose-rollback <batch-id> [--json]   Create a typed rollback proposal bound to the exact batch state",
    "  operation authorize <op-id> --digest <digest> [--json]   Authorize the exact proposed plan or batch; changed state refuses",
    "  operation show <op-id> [--json]   Show the operation's inspection/proposal/preview/validation/authorization/execution/verification phases",
    "  update rollback-batch <batch-id> --yes [--operation op-id] [--no-redeploy] [--json]   Restore every mod in a batch; --operation requires a typed authorization and records execution/verification",
    "  update gc [--keep VERSIONS] [--keep-records N] [--dry-run] [--json]   Prune captured versions and update records into trash",
    "  update auth [status|set|clear] [--json]   Show, store (stdin) or clear the Nexus API key in Windows Credential Manager",
    "  game version [--refresh] [--json]   Detect and record the installed game version/build",
    "  overwrites [profile] [--json]     Per-mod effective overwrite state (overrides / overridden / both, full or partial)",
    "  environment build <profile> [--copy|--clone|--hardlink] [--hash-links] [--force] [--json]   Build an isolated environment (default: block-clone large assets where supported, copy the rest; --copy forces pure copies; --hardlink opts into shared storage, not a write barrier); the profile's preflight runs first, and --force overrides its blockers as prepare-run --force does",
    "  environment status <profile> [--json]  Show the environment manifest and size",
    "  environment verify <profile> [--recipe <sha256>] [--json]  Check the environment against its manifest; --recipe also requires a matching recipe digest",
    "  environment launch <profile> [--shared|--save-set <set>|--new-save-set <set> [--from-live|--from-empty|--from-set <set> [--revision <id>]]] [--save-root <path>]... [--no-wait] [--accept-live] [--allow-cloud] [--json]   Launch the isolated environment; by default the bound set or the first-use vault is managed transactionally (--shared disables managed saves)",
    "  environment rebuild <profile> [--copy|--clone|--hardlink] [--hash-links] [--force] [--json]  Rebuild the isolated environment (previous one goes to trash; --hardlink opts into shared storage; --force overrides preflight blockers)",
    "  environment refresh <profile> [--json]   Re-render the environment's ModLoader profile (disable/priority changes) without rebuilding content",
    "  environment delete <profile> --yes [--json]   Move the environment to trash",
    "  environment mode <profile> [native|environment|vfs] [--json]   Show or set how the profile launches",
    "  launch-active [--game path] [--dry-run] [--json]   Launch the active profile through its deployment mode (environment, native journaled run, or VFS); used by the Steam launch shim",
    "  backup create|list|verify <id>|restore <id>|prune [--game path] [--global] [--orphans] [--reason text] [--keep N] [--yes] [--json]   Verified control-state snapshots (profiles, mod configs, settings, registries); restore requires --yes; prune --orphans removes stores for missing game roots",
    "  vfs status [--json]              Report whether the optional USVFS provider is installed, ABI-compatible and capable of mounting/launching",
    "  vfs plan [profile] [--json] [--game]   Show the overlay mount plan a VFS provider would receive (no mounting)",
    "  vfs probe [--json] [--game]      End-to-end check: mount a disposable directory and have cmd.exe read a virtual file",
    "  vfs launch <profile> [--save-set <set>|--shared] [--accept-live] [--allow-cloud] [--no-verify] [--allow-existing-writes] [--force] [--json] [--game]   Launch the profile through the VFS provider (waits; runs the profile's preflight first, and --force overrides its blockers as prepare-run --force does; verifies library drift; --allow-existing-writes is required when the provider cannot isolate writes to existing files)",
    "  mod compat <id>|--all [--supported v1,v2] [--unsupported v1,v2] [--build-range MIN..MAX] [--mode warn|block] [--detect] [--clear] [--check] [--json]   Show or set game-version compatibility; --detect fills unconfirmed ranges from readme prose",
    "  mod remove <id> [--yes] [--keep-library] [--dry-run]   Remove an imported mod and its profile entries
  mod repair-package <id>          Repair a double-encoded mod package path when the real file exists",
    "  preflight [profile] [--force] [--verify] [--json]  Check review/compat/library blockers before materializing",
    "  last-run [--json] [--game]       Show the latest run outcome and log tails",
    "  saves [discover|snapshot|history|record|restore|prune|policy] [--save-root] [--save-backup off|snapshot|prompt] [--game]   Save policy, provenance and explicit restore",
    "  saves inspect <save-file> [--json]   Read-only GTA SA save metadata (size/checksum, version, name, money, missions)",
    "  saves edit <save-file> --output <new-file> [--name TEXT] [--money N] [--json]   Write a checksum-recalculated derived GTA SA save; the original is never modified",
    "  saves dump <save-file> [--block N] [--hex] [--json]   Read every documented GTA SA block (framing, checksum, typed views)",
    "  saves get <save-file> <address> [--json]   Read one named or raw save field by address (e.g. player_info.money, tags.0, block.16.u32.0x148)",
    "  saves patch <save-file> --set address=value ... [--output new] [--backup-dir dir] [--json]   Edit fields; default writes in place after a verified backup under save-editor-backups, --output writes a derived file",
    "  saves diff <left> <right> [--json]   List every named field whose value differs between two saves",
    "  saves copy <source> <target> --output <new> (--block N | --address PREFIX) ... [--json]   Reproduce state by copying whole blocks or named-field prefixes between saves",
    "  saves preset --list | saves preset <save-file> <name> [--output new] [--backup-dir dir] [--json]   Apply built-in presets (tags-complete, tags-clear, money-rich, wanted-clear, health-armor, weapons-loadout, stunt-jumps-complete) as explicit field writes",
    "  saves artifact inspect <path> [--provider KIND] [--format NAME] [--json]   Validate an InputTrace (TOML/JSON) or emulator state before linking it as experiment evidence",
    "  saves replay <trace> [--output <jsonl>] [--simulate] [--check <sha256>] [--json]   Consume a validated InputTrace as an ordered replay stream, optionally apply it to the input-state model, and verify its digest",
    "  saves runtime status [--profile name] [--json]   Inspect the game runtime bridge heartbeat, process identity and capabilities",
    "  saves runtime request <save-set> [--profile name] [--reason TEXT] [--active] [--json]   Ask an active runtime bridge to capture into a manager-owned staging directory",
    "  saves runtime ingest <request-id> [--json]   Validate a bridge response, hash its staging tree and import a runtime revision",
    "  saves set list|create <name>|show <name>|diff <set> <rev> [rev]|link|unlink <set> <rev> --provider <kind> --artifact <path>|providers|import <set> <dir|state-file> [--provider runtime|emulator|input-lab|xvpe] [--format NAME]|branch <set> <rev> <new>|label <set> <rev>|bind <profile> <set>|unbind <profile>|gc [--dry-run] [--from-live|--empty|--from-set SET] [--save-root PATH]... [--json]   Manage independent save sets, imported runtime snapshots and the shared object store; a single file is accepted only for machine-state providers; `providers` lists capture contracts",
    "  saves session begin --set <name>|end|recover|list [--revision id] [--profile p] [--backend environment] [--save-root PATH]... [--accept-live] [--allow-cloud] [--keep-live] [--json]   Transactional vault sessions; begin materializes, end captures and restores",
    "  save-history [--json] [--game]   Alias for the saves history view",
    "  profile-for-save <save> [--json]  Which recorded profile/run produced a save",
    "  reconstruct --save <save> [--mod-roots a;b] [--json]  Rank archives by mtime near the save (inference)",
    "  adopt [--json] [--apply] [--merge] [--profile name] [--activate] [--game]   Discover the installed game; --apply writes a draft profile from detected mod folders; --merge adds missing folders to an existing profile",
    "  bootstrap verify [--json] [--learn] [--game]   Verify the executable, LAA and runtime layer",
    "  bootstrap-plan [profile] [--json] [--game]   List runtime/bootstrap files a run will not copy, with source, destination and whether they are installed",
    "  bootstrap-install <mod-id> [--dry-run] [--json] [--game]   Install one mod's bootstrap roots as a reversible runtime layer (backups recorded; the game executable is never touched)",
    "  bootstrap-uninstall <mod-id> [--dry-run] [--json] [--game]   Restore or remove the files a bootstrap-install recorded",
    "  bootstrap-status [--json] [--game]   Show recorded bootstrap installs and whether their files are unchanged, changed or missing",
    "  games [--json] [--roots a;b] [--register] [--forget id]   Discover supported game installs and variants (no --roots scans the last-used and registered install folders); --forget drops a registered instance",
    "  steam status|libraries|workshop <app-id|instance> [--library dir] [--json]   Read Steam app manifests, library folders and installed workshop items (read-only; libraries marks supported installs as registered or not)",
    "  steam intercept install|status|remove|restore-backup [--all|--game path]... [--account id] [--yes] [--dry-run] [--replace] [--json]   Install, remove or restore the three-choice Steam launch prompt for every supported Steam install; changes require Steam to be closed and back up localconfig.vdf",
    "  support-bundle --output <folder> [--json]   Write state, doctor, environment, Steam/Special K facts and the log tail for diagnosis (read-only)",
    "  sk status|logs [--root dir] [--game path] [--json]   Read Special K's blacklist, whitelist, game profiles and per-game logs (read-only)",
    "  sk local install|remove|status [profile] [--root dir] [--game path] [--json]   Manage a local Special K d3d9 wrapper and tuned config inside the profile's environment",
    "  deps [--json] [--write-catalog <path>] [--declared [--profile name] [--satisfy]]   Report dependencies; --declared shows package-metadata requirements for a profile and --satisfy enables imported providers; --write-catalog writes a fill-in catalog template",
    "  fetch <id> --yes [--url <https>] [--sha256 <hex>] [--allow-unverified]   Download a dependency after explicit confirmation",
    "  review <mod-id> <state>          Set a mod's review state (approved/needs-review/auto)",
    "  review-queue [profile] [--json]  List enabled packages awaiting review with their install roots and the approval command",
    "  oiv inspect <package.oiv> [--json]   List what an OpenIV package would write: archives, destinations, sources and its metadata",
    "  oiv export <mod-id> --archive <rpf> --dest <path> [--include ext] [--all-files]  Build an OpenIV package scaffold for GTA IV/V (manual apply)",
    "  compat [--profile] [--fix] [--json]      Check semantic SA compatibility rules (--fix applies safe fixes)",
    "  explain <target> [--profile] [--json] [--diff [--lines N]] [--patch-template]   Show providers, winner, ModLoader priority and (--diff) the settings lines each copy changes; --lines caps a provider comparison in the text report (JSON stays complete); --patch-template prints a portable patch that keeps the losing mod's values",
    "  conflicts [profile] [--json] [--diff [--limit N] [--lines N]] [--by-mod] [--assets]   List files two or more mods share and their winner, external-tool steps two mods share, files a copy and a step both claim, and runtime/bootstrap files more than one mod ships; --diff adds line-level config differences (--limit caps targets, --lines caps differences per target), --by-mod summarizes wins/losses per mod for ordering decisions, --assets groups contested targets by the adapter's asset family",
    "  conflict-prefer <profile> <winner> <loser>   Make a conflict pair's current loser win: move <loser> after <winner> (give the pair as `conflicts --by-mod` lists it)",
    "  foreign diff <installed.ini> [--profile name] [--game path] [--json]   Compare a foreign manager's installed files with a profile's plan targets (what a switch drops and adds)",
    "  foreign apply <installed.ini> [--profile name] [--apply] [--json]   Enable the profile's mods the foreign manager records as installed (preview unless --apply)",
    "  foreign state <installed.ini> [--json]   List the mods a Fluffy Manager installation records (names, install types, file counts); read-only",
    "  foreign scan <dir> [--json]   Describe mod archives in a folder (Fluffy Games/<GAME>/Mods, downloads) with shape and declared metadata; read-only",
    "  asset inspect <img> [--limit N] [--filter TEXT] [--json]   Read-only GTA SA VER2 IMG directory listing (entries, sector sizes, bounds)",
    "  asset extract <img> <entry> --output <file> [--json]   Extract one VER2 entry (sector padding preserved) to a new file",
    "  asset replace <img> <entry> --payload <file> --output <img> [--json]   Add or replace one VER2 entry in a derived archive; the source is never modified",
    "  asset verify <img> [--json]   Structural VER2 verification (bounds, empty/duplicate names, overlapping ranges); exits nonzero when invalid",
    "  asset remove <img> <entry> --output <img> [--json]   Remove one VER2 entry into a derived archive; the source is never modified",
    "  package browse [--query TEXT] [--json]   Browse imported packages with release, source, profile membership, compatibility and last update-check state",
    "  storefront browse <dir> [--query TEXT] [--json]   Discover packages in a local source directory using import analysis; shows installable, needs-review and refused entries without installing",
    "  storefront install <dir> <package-id> [--profile name|--no-profile] [--json]   Import a discovered package and optionally add it to a profile",
    "  storefront search <query> [--nexus DOMAIN] [--limit N] [--save] [--json]   Search GitHub, or Nexus Mods with --nexus <game-domain>, as external package candidates; --save merges them into the catalog",
    "  storefront catalog [--query TEXT] [--json]   List persisted external discoveries by provider, name and URL",
    "  storefront resolve --github owner/repo|--nexus DOMAIN MOD-ID [--json]   Resolve a search result to release assets or the Nexus main file without downloading it",
    "  storefront fetch --github owner/repo [--asset NAME]|--nexus DOMAIN MOD-ID --output FILE [--json]   Download a resolved asset with size/hash verification when available; import remains a separate reviewed step",
    "  storefront acquire --github owner/repo|--nexus DOMAIN MOD-ID --output FILE [--as-id ID] [--json]   Fetch a resolved asset and create a typed import proposal requiring authorization",
    "  runtime-hook --adapter NAME --pid N --save-root PATH... [--profile name] [--once] [--heartbeat-secs N]   Run the cooperative external game hook: heartbeat, capture requests into manager staging, no injection",
    "  engine inspect [--json]   Read-only executable capability report: bitness, LAA, subsystem, image base, renderer/loader files",
    "  dev-link <folder> --profile <name> --target <game-relative path> [--source <subpath>] [--id name] [--json]   Register a working folder as an in-place local package and add it to a profile (edits are picked up on the next run; nothing is copied to the library)",
    "  dev-status [profile] [--refresh] [--json]   List in-place packages (dev links, adopted folders) with current file counts, file-level drift since link and profile state; --refresh re-baselines after a deploy",
    "  dev-unlink <id> [--profile <name>] [--json]   Stop using a dev folder: remove it from one profile, or from every profile plus the local package/config (moved to trash; the source folder is never touched)",
    "  experiment [profile] [--output path] [--json]   Write a portable experiment record: profile identity, environment recipe/game version, bound save revision/provider, mod source hashes and a digest",
    "  experiment spec [profile] [--output path] [--json]   Write the experiment specification (requested environment inputs, mods, save revision/artifacts, optional design) separately from observed state and execution",
    "  experiment design [profile] [--file path] [--json]   Show or record the operator-authored hypothesis, intervention, variables, controls, measurements and validity criteria",
    "  experiment bundle [profile] [--output dir] [--json]   Retain a specification + record + verification manifest bundle, rehashing linked artifacts",
    "  experiment results [profile] [--file path] [--json]   Show or record observations, outcome (confirmed/refuted/inconclusive), conclusion and evidence",
    "  experiment verify <record> [--json]   Compare a saved experiment record with the current environment; exits nonzero on a mismatch",
    "  experiment compare <a> <b> [--json]   Compare two saved experiment records (cross-machine/archived); exits nonzero on a mismatch",
    "  assets [profile] [--family <texture|model>] [--match <pattern>] [--from <mod-id>] [--external] [--json]   List the profile's content targets with their providers (the pick-list for compose); --external lists the game files external-tool steps declare they write",
    "  configs [profile] [--match <pattern>] [--from <mod-id>] [--json]   List the profile's key=value configs (ReShade/ENB presets, ini/cfg) with their setting counts",
    "  compose <output-dir> --take <target pattern> | --take-family <texture|model> [--from <mod-id>] ... [--skip <pattern>]... [--plan file] [--save-plan file] [--import] [--profile name] [--dry-run] [--json]   Build a package from files picked out of the profile (winner per target unless --from names a mod); --import adds it to the profile; plans replay a saved selection",
    "  preset inspect <file> [--json]   List a key/value config's settings (ReShade preset, ENB ini) with sections and line numbers",
    "  preset mix <base> <overlay> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run] [--save-plan <file>]   Apply chosen overlay settings onto the base; with no --only, every shared setting whose value differs takes the overlay value; --save-plan writes the pick as a mix-plan recipe",
    "  preset mix-plan <base> --plan <file> --output <file> [--dry-run] [--json]   Apply an ordered recipe of overlays (versioned JSON {version,picks:[{from,only?}]}) so chosen settings can come from several presets in one document",
    "  preset diff-profile <profile> --target <game-relative config> [--from <mod-id>] [--json]   List settings that differ between a deployed config's winner and a losing provider (nearest loser by default)",
    "  preset mix-profile <profile> --target <game-relative config> [--from <mod-id>] [--only <Section/Key>|Key|Section/*]... [--plan <file>] [--save-plan <file>] [--dry-run] [--json]   Take chosen settings from a losing provider (nearest loser by default), or from an ordered recipe of providers with --plan, and record them as profile patches (any key=value config: ReShade, ENB, …)",
    "  preset diff <a> <b> [--json]   List settings that differ between two configs with both values and line numbers",
    "  preset export-patches <base> <overlay> --target <game-relative path> --output <file> [--only <Section/Key>|Key|Section/*]... [--dry-run]   Write the mix as a portable profile patch document (profile-import-patches reads it)",
    "  load-order [profile] [--json] [--apply] [--rule before after]... [--clear-rules] [--import-list path [--mo2|--bethesda] [--apply-activation] [--dry-run]] [--import-loot path]... [--export-list path [--mo2]] [--export-loot path]   Solve ordering constraints; --apply writes the order; --rule stores a profile-scoped before/after rule and --clear-rules removes them; --import-list applies an MO2 modlist.txt, Bethesda plugins.txt or plain ordered list (--mo2: top is highest priority; --bethesda: unprefixed lines are disabled and * is enabled); --import-loot reads one or more LOOT userlist/masterlist YAML documents, merged as LOOT merges them (--apply writes the result); --export-list writes the current order as an MO2 modlist.txt (--mo2) or Bethesda plugins.txt for another manager; --export-loot writes the derived ordering rules as a LOOT userlist",
    "  report state [--json] [--output path] [--game]   Generate the durable game/mod state report",
    "  report provenance [--json] [--output path]   Library provenance: import identity, release/source metadata, captured versions and profiles",
    "  report gate [profile] [--json] [--output path] [--game]   Measure the per-game completion gate (inventory, requirements, dependencies, conflicts, deploy, runtime, saves; manual items named)",
    "  logs [game-root]                 Show the persistent diagnostics log (recent lines)",
    "  init [game-root]                 Create manager state folders",
    "  profiles [game-root]             List profiles",
    "  profile-diff <left> <right> [--game path] [--json]   Compare mod membership, enabled state and load order between two profiles",
    "  profile-new <name> [game-root]   Create a profile manifest",
    "  profile-use <name> [--game path] Set the active profile",
    "  profile-copy <src> <dest>        Copy a profile to a new name",
    "  profile-rename <old> <new>       Rename a profile",
    "  profile-display <profile> [--title TEXT] [--description TEXT] [--clear] [--json]   Show or set the profile's display title and description",
    "  profile-delete <name>            Delete a profile",
    "  profile-args <name> <arg>... [--game p]  Set profile launch arguments; after `--` every word is the game's, `--game` included",
    "  profile-root <name> <mod> <src> on|off  Toggle a mod's install root for a profile",
    "  profile-root-target <name> <mod> <src> <target>  Retarget a mod's install root for a profile",
    "  option <mod-id> <option> on|off  Select or clear one of an imported package's option groups without re-importing it (the library source is re-analysed)",
    "  scan [mod-root ...]              Inventory archives and folders",
    "  analyze <archive-or-folder>      Detect install roots, options, risks, and compatibility hints
                                  (--deep also inspects nested archives)",
    "  dry-install <package> [options]  Build a no-write install plan",
    "  install <package> --permanent [--force] [--operation op-id]   Apply plan with backups and a journal; --operation requires a typed deployment authorization",
    "  config-new <package> [options]   Write human-editable mod JSON config",
    "  import-batch <folder> [options]   Import every .zip/.7z/.rar/.wrap in a folder serially; failures are reported and the batch continues",
    "  import <package> [options]       Pre-extract package into library and write mod JSON (--all-options selects option groups; --refresh-roots adopts planner-corrected roots; --as-id reuses an existing mod id; --operation requires a typed authorization; --dry-run previews the plan without extracting or writing)",
    "  profile-json <name> [game-root]  Write human-editable profile JSON",
    "  profile-export <name> [--output path]   Export a profile plus mod configs as a portable bundle",
    "  profile-import <bundle> [--name n] [--activate] [--force]   Import a profile bundle",
    "  profile-add <profile> <mod|mod.json>   Add an imported mod (by id) or a mod config file to a profile",
    "  profile-show <profile> [--game]  Show enabled mods and load order",
    "  profile-enable <profile> <mod>   Enable a profile mod",
    "  profile-disable <profile> <mod>  Disable a profile mod",
    "  profile-order <profile> <mod> N  Set profile load order",
    "  profile-ignore <profile> <file>   Ignore one file inside mods via ModLoader IgnoreFiles",
    "  profile-unignore <profile> <file> Remove a file from the IgnoreFiles list",
    "  profile-skip <profile> <file>    Do not copy a file/pattern during runs (* and ? allowed)",
    "  profile-unskip <profile> <file>  Remove a file from the skip list",
    "  profile-patch <profile> <target> --op replace-line|remove-line|insert-after|append-line|set-key|remove-key [--match text] [--line text] [--key text --value text [--section name]]   Add a patch applied after a run's copies (key ops understand key=value, key: value and token tables, with optional [Section] scope)",
    "  profile-patches <profile> [--json] [--preview <target>]   List a profile's line patches; --preview applies them in memory to the current file and reports added/removed lines without running",
    "  profile-export-patches <profile> --output <path>   Write a profile's patches as a portable JSON file",
    "  profile-import-patches <profile> <path> [--replace]   Merge a portable patch file into a profile (--replace swaps the profile's patch map)",
    "  profile-unpatch <profile> [target]   Remove one target's patches, or all of them",
    "  profile-winner <profile> <dest-pattern> <mod-id>   Force a destination's file winner",
    "  profile-unwinner <profile> <dest-pattern>   Clear a winner override",
    "  step-choice <profile> <file-or-archive::destination> <mod-id>   Record which mod's package or step to apply for a game file written by several, including a copy-vs-step or duplicated bootstrap file",
    "  step-unchoice <profile> <file-or-archive::destination>   Clear that step decision",
    "  step-suggest <profile> [--json] [--apply]   Suggest (and with --apply record) the load-order-latest provider for every undecided shared external-tool target",
    "  profile-priority <profile> <folder> N|off   Set/clear a ModLoader folder priority override",
    "  profile-save-policy <profile> [--mode] [--save-root] [--backup-dir] [--retention] [--clear]   Set profile save policy",
    "  profile-variant <profile> <id|none>   Bind a profile to a launch variant",
    "  profile-launcher <profile> <exe|none>   Set a profile's launcher executable",
    "  profile-online <profile> <single-player|online|unspecified> [--acknowledge]   Declare whether the profile is for online or single-player play; a single-player managed launch requires verified offline arguments, and an online launch with enabled mods requires --acknowledge",
    "  profile-remove <profile> <mod>   Remove a mod from a profile",
    "  profile-all-off <profile>        Disable every mod (vanilla mode)",
    "  profile-all-on <profile>         Enable every mod in a profile",
    "  plan-run [profile] [--check-identical] [--json] [--game]   Preview files, sizes and overwrites without writing; --check-identical also reports destinations a run would skip or replace",
    "  prepare-run [profile] [--launch] [--no-modloader-profile] [--activate] [--force] [--json] [--game]   Materialize a profile (default: active); --activate sets the managed ModLoader profile; --force overrides preflight blockers; --json reports the journal and overrides",
    "  cleanup-run <journal> [--keep-ini] [--game]   Remove temporary materialized files; files changed during play are kept in the trash",
    "  extract-stage <package> [options] Extract package into managed staging only",
    "  rollback <journal> [--game path] Restore a recorded install transaction",
    "  recover [game-root]              Recover an interrupted permanent install and interrupted managed save sessions",
];

fn print_command_usage()
{
    println!("Commands:");
    for line in COMMAND_USAGE_LINES
    {
        println!("{line}");
    }
    println!();
}

/// Help for a single command: its synopsis plus the option groups that apply.
/// Falls back to a pointer to full help when the command is unknown.
fn print_command_help(command: &str)
{
    println!("sa-mod-manager {command}");
    println!();
    let matches: Vec<&&str> = COMMAND_USAGE_LINES
        .iter()
        .filter(|line| command_line_name(line) == command)
        .collect();
    if matches.is_empty()
    {
        println!("Unknown command `{command}`. Run `sa-mod-manager help` for all commands.");
        return;
    }
    for line in matches
    {
        println!("{line}");
    }
    println!();
    print_plan_option_usage();
    print_global_option_usage();
}

/// The command token a usage line describes (first word after the indent).
fn command_line_name(line: &str) -> &str
{
    return line.split_whitespace().next().unwrap_or("");
}

fn print_plan_option_usage()
{
    println!("Plan options:");
    println!("  --game <path>                    Override game root");
    println!("  --profile <name>                 Profile name for generated plan");
    println!("  --include <source-root>          Include an optional/install root");
    println!("  --exclude <source-root>          Exclude an install root");
    println!("  --manifest                       Write package and plan manifests");
    println!();
}

fn print_default_usage()
{
    // Resolved defaults after config file + env overrides, not just the
    // compiled-in fallbacks.
    let configured_roots = default_mod_roots();
    let mod_roots = if configured_roots.is_empty() {
        "(none set — pass folders to `scan` or set mod_roots in the config)".to_string()
    } else {
        configured_roots
            .iter()
            .map(|root| root.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!("Defaults (config/env overridable):");
    println!("  game root: {}", default_game_root_path().display());
    println!("  mod roots : {mod_roots}");
    if let Some(path) = crate::settings::config_file_path()
    {
        println!(
            "  config    : {} (run `config-init` to create)",
            path.display()
        );
    }
}

fn handle_load_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut mo2 = false;
    let mut bethesda = false;
    let mut apply_activation = false;
    let mut dry_run = false;
    let mut import_list: Option<PathBuf> = None;
    let mut import_loot: Vec<PathBuf> = Vec::new();
    let mut export_list: Option<PathBuf> = None;
    let mut export_loot: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut rules: Vec<(String, String)> = Vec::new();
    let mut clear_rules = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--mo2" => mo2 = true,
            "--bethesda" => bethesda = true,
            "--apply-activation" => apply_activation = true,
            "--dry-run" => dry_run = true,
            "--rule" => {
                let before = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                let after = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                rules.push((before, after));
            }
            "--clear-rules" => clear_rules = true,
            "--import-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-list needs a path"))?;
                import_list = Some(PathBuf::from(value));
            }
            "--import-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-loot needs a path"))?;
                import_loot.push(PathBuf::from(value));
            }
            "--export-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-list needs a path"))?;
                export_list = Some(PathBuf::from(value));
            }
            "--export-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-loot needs a path"))?;
                export_loot = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("load-order takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if mo2 && bethesda
    {
        return Err(usage_error(
            "--mo2 and --bethesda describe different list formats; pass one",
        ));
    }
    let list_operations = usize::from(import_list.is_some())
        + usize::from(!import_loot.is_empty())
        + usize::from(export_list.is_some())
        + usize::from(export_loot.is_some());
    if list_operations > 1
    {
        return Err(usage_error(
            "pass at most one of --import-list, --import-loot, --export-list or --export-loot",
        ));
    }
    // Only an --import-list has a dry run. Accepted elsewhere it was
    // ignored, and --rule or --apply wrote the profile during a "dry run".
    if dry_run && import_list.is_none()
    {
        return Err(usage_error(
            "--dry-run previews an --import-list; without --apply the order is only shown, and --rule and --clear-rules always write",
        ));
    }
    let edits_rules = clear_rules || !rules.is_empty();
    if edits_rules && list_operations > 0
    {
        return Err(usage_error(
            "--rule and --clear-rules edit the profile; pass them without an import or export option",
        ));
    }
    if edits_rules
    {
        update_profile_order_rules(
            &game_root,
            &profile,
            if clear_rules
            {
                RuleClear::Clear
            }
            else
            {
                RuleClear::Keep
            },
            &rules,
        )?;
    }
    let exports_only = export_list.is_some() || export_loot.is_some();
    if exports_only && apply
    {
        return Err(usage_error(
            "--apply writes an imported order; export options only read the current one",
        ));
    }
    if let Some(path) = export_loot
    {
        let report = export_loot_userlist(&game_root, &profile, &path)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} ordering rule(s) for {} plugin(s) to {}",
                report.rules, report.plugins, report.path
            );
        }
        return Ok(());
    }
    if let Some(path) = export_list
    {
        let report = export_profile_order(
            &game_root,
            &profile,
            &path,
            if mo2
            {
                ExternalOrderFormat::Mo2
            }
            else
            {
                ExternalOrderFormat::Plain
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} mod(s) ({} enabled, {} disabled) as {} to {}",
                report.mods, report.enabled, report.disabled, report.format, report.path
            );
        }
        return Ok(());
    }
    if !import_loot.is_empty()
    {
        let report = import_loot_order(
            &game_root,
            &profile,
            &import_loot,
            if apply
            {
                DryRun::Apply
            }
            else
            {
                DryRun::Check
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT import: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: {} LOOT rule entries read, {} constraint(s), {} name(s) unmatched{}",
                report.rules,
                report.constraints.len(),
                report.unmatched.len(),
                if report.applied {
                    "; order applied"
                } else {
                    " (preview; pass --apply to write the order)"
                }
            );
            for name in &report.unmatched
            {
                println!("  unmatched: {name}");
            }
            for group in &report.unmatched_groups
            {
                println!("  unmatched group: {group}");
            }
            if report.persisted_rules > 0
            {
                println!(
                    "  stored {} rule(s) on the profile; a later solve keeps them",
                    report.persisted_rules
                );
            }
            print_load_order_body(&report.order, &report.constraints, &report.cycle);
        }
        if !report.cycle.is_empty()
        {
            return Err(AppError::Usage(format!(
                "LOOT import leaves an unsatisfiable cycle involving {}",
                report.cycle.join(", ")
            )));
        }
        return Ok(());
    }
    if let Some(path) = import_list
    {
        let import_format = if mo2
        {
            ExternalOrderFormat::Mo2
        }
        else if bethesda
        {
            ExternalOrderFormat::Bethesda
        }
        else
        {
            ExternalOrderFormat::Plain
        };
        let imported = import_profile_order(
            &game_root,
            &profile,
            &path,
            ImportOrderOptions {
                format: import_format,
                apply_activation,
                dry_run,
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "matched": imported.matched,
                "unmatched": imported.unmatched,
                "activated": imported.activated,
                "deactivated": imported.deactivated,
            }))
            .map_err(|err| AppError::Tool(format!("serialize import: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        let applied = if dry_run { "would apply" } else { "applied" };
        println!(
            "profile `{profile}`: {} listed mod(s) {applied}, {} name(s) unmatched{}",
            imported.matched.len(),
            imported.unmatched.len(),
            if dry_run { " (dry run; nothing written)" } else { "" }
        );
        if imported.activated + imported.deactivated > 0
        {
            let activation = if dry_run { "would enable" } else { "enabled" };
            println!(
                "activation: {activation} {}, {} disabled",
                imported.activated, imported.deactivated
            );
        }
        for name in imported.unmatched
        {
            println!("  unmatched: {name}");
        }
        return Ok(());
    }
    let report = if apply
    {
        apply_load_order(&game_root, &profile)?
    }
    else
    {
        plan_load_order(&game_root, &profile)?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize load order: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("profile: {}", report.profile);
        print_load_order_body(&report.order, &report.constraints, &report.cycle);
        // A rule shown as applied shapes this suggestion; a run deploys the
        // profile's own order until the suggestion is written.
        let is_unwritten = !apply && report.order.iter().any(|entry| entry.current_order != entry.suggested_order);
        if is_unwritten
        {
            println!("suggested order only; `load-order {profile} --apply` writes it to the profile");
        }
    }
    if !report.cycle.is_empty()
    {
        return Err(AppError::Usage(format!(
            "load order has an unsatisfiable cycle involving {}",
            report.cycle.join(", ")
        )));
    }
    return Ok(());
}

fn handle_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("preset needs a subcommand: inspect or mix"))?;
    let mut json = false;
    let mut dry_run = false;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut overlay_from: Option<String> = None;
    let mut plan: Option<PathBuf> = None;
    let mut save_plan: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut only: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--output" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--target" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--target needs a game-relative path"))?;
                target = Some(value);
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                overlay_from = Some(value);
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a path"))?;
                plan = Some(PathBuf::from(value));
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            "--only" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--only needs a selector"))?;
                only.push(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "inspect" => handle_preset_inspect(&positional, OutputMode::from_json(json)),
        "diff" => handle_preset_diff(&positional, OutputMode::from_json(json)),
        "mix" => handle_preset_mix(
            &positional,
            PresetMixRequest {
                output,
                only,
                dry_run,
                save_plan,
            },
        ),
        "mix-plan" => handle_preset_mix_plan(
            &positional,
            PresetMixPlanRequest {
                plan,
                output,
                dry_run,
                json,
            },
        ),
        "export-patches" => handle_preset_export(
            &positional,
            PresetExportRequest {
                output,
                target,
                only,
                dry_run,
            },
        ),
        "diff-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_diff_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                json,
            })
        }
        "mix-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_mix_profile(PresetProfileMixRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                plan: plan.as_deref(),
                save_plan: save_plan.as_deref(),
                dry_run,
                json,
            })
        }
        other => Err(AppError::Usage(format!(
            "unknown preset subcommand `{other}`; expected inspect, diff, mix, export-patches or mix-profile"
        ))),
    };
}

fn handle_preset_inspect(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    let path = positional
        .first()
        .ok_or_else(|| usage_error("preset inspect needs a file"))?;
    let entries = inspect_preset(Path::new(path))?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|err| AppError::Tool(format!("serialize preset: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    for entry in &entries
    {
        let section = entry
            .section
            .as_deref()
            .map(|section| format!("[{section}] "))
            .unwrap_or_default();
        println!("{section}{} = {} (line {})", entry.key, entry.value, entry.line);
    }
    return Ok(());
}

fn handle_preset_diff(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset diff needs <base> and <overlay> files"));
    }
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let differences = diff_presets(&base_text, &overlay);
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&differences)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&differences);
    return Ok(());
}

struct PresetExportRequest
{
    output: Option<PathBuf>,
    target: Option<String>,
    only: Vec<String>,
    dry_run: bool,
}

fn print_preset_differences(differences: &[crate::planning::PresetDifference])
{
    for difference in differences
    {
        let label = difference
            .section
            .as_deref()
            .map(|section| format!("[{section}] {}", difference.key))
            .unwrap_or_else(|| difference.key.clone());
        match (&difference.base, &difference.overlay)
        {
            (Some(base), Some(overlay)) => println!(
                "{label}: base={} (line {}) overlay={} (line {})",
                base.value, base.line, overlay.value, overlay.line
            ),
            (Some(base), None) => {
                println!(
                    "{label}: base={} (line {}) (only in base)",
                    base.value, base.line
                );
            }
            (None, Some(overlay)) => println!(
                "{label}: overlay={} (line {}) (only in overlay)",
                overlay.value, overlay.line
            ),
            (None, None) => {}
        }
    }
}

fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    }
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base = read_preset_document(Path::new(&positional[0]))?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let mixed = mix_presets(&base.text, &overlay, &request.only);
    println!("applied: {}", mixed.applied);
    for key in &mixed.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &mixed.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if let Some(plan_path) = &request.save_plan
    {
        let picks = vec![PresetMixPlanPick {
            from: positional[1].clone(),
            only: request.only.clone(),
        }];
        let document = preset_mix_plan_document(&picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}\n"))?;
        println!("plan: {}", plan_path.display());
    }
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let content = encode_text_strict(&mixed.text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    println!("wrote: {}", output.display());
    return Ok(());
}

struct PresetMixRequest
{
    output: Option<PathBuf>,
    only: Vec<String>,
    dry_run: bool,
    save_plan: Option<PathBuf>,
}

fn handle_preset_mix_plan(
    positional: &[String],
    request: PresetMixPlanRequest,
) -> Result<(), AppError>
{
    let Some(base_path) = positional.first() else {
        return Err(usage_error("preset mix-plan needs a <base> file"));
    };
    let Some(plan_path) = request.plan else {
        return Err(usage_error("preset mix-plan needs --plan <file>"));
    };
    let Some(output) = request.output else {
        return Err(usage_error(
            "preset mix-plan needs --output <file> (or --dry-run)",
        ));
    };
    let base = read_preset_document(Path::new(base_path))?;
    let picks = read_preset_mix_plan(&plan_path)?;
    let mut inputs: Vec<&Path> = vec![Path::new(base_path), plan_path.as_path()];
    inputs.extend(picks.iter().map(|pick| Path::new(&pick.from)));
    refuse_output_over_input(&output, &inputs)?;
    let (mixed_text, reports) = mix_preset_plan(&base.text, &picks)?;
    let applied: usize = reports.iter().map(|report| report.applied).sum();
    if request.json
    {
        let document = serde_json::json!({
            "base": base_path,
            "output": output.display().to_string(),
            "applied": applied,
            "picks": reports,
        });
        let report_text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        println!("{report_text}");
    }
    else
    {
        println!("applied: {applied}");
        for (index, report) in reports.iter().enumerate()
        {
            println!(
                "pick {}: {} applied {}",
                index + 1,
                report.source,
                report.applied
            );
            for key in &report.unmatched_keys
            {
                println!("  unmatched key: {key}");
            }
            for selector in &report.unmatched_selectors
            {
                println!("  selector matched nothing: {selector}");
            }
        }
    }
    if request.dry_run
    {
        if !request.json
        {
            println!("dry run: would write {}", output.display());
        }
        return Ok(());
    }
    let content = encode_text_strict(&mixed_text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    if !request.json
    {
        println!("wrote: {}", output.display());
    }
    return Ok(());
}

struct PresetMixPlanRequest
{
    plan: Option<PathBuf>,
    output: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error(
            "preset export-patches needs <base> and <overlay> files",
        ));
    }
    let Some(target) = request.target else {
        return Err(usage_error(
            "preset export-patches needs --target <game-relative path>",
        ));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset export-patches needs --output <file>"));
    };
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let document = preset_patch_document(&base_text, &overlay, &request.only, &target)?;
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get(&target))
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!("operations: {operations}");
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset patches: {err}")))?;
    write_text_atomic(&output, &format!("{text}\n"))?;
    println!("wrote: {}", output.display());
    return Ok(());
}

/// Refuse an output that is one of the command's own input files, in any
/// spelling. A mix written over its base replaced the player's original
/// preset with no backup, and one written over its overlay lost every
/// setting the mix did not pick: a derived file goes to a new path.
fn refuse_output_over_input(output: &Path, inputs: &[&Path]) -> Result<(), AppError>
{
    // A file that does not exist yet is no input; the real path of one that
    // does names it in every spelling, case and link included.
    let Ok(output_file) = fs::canonicalize(output) else {
        return Ok(());
    };
    let Some(input) = inputs
        .iter()
        .find(|input| fs::canonicalize(input).is_ok_and(|input_file| input_file == output_file))
    else
    {
        return Ok(());
    };
    return Err(usage_error(&format!(
        "--output {} is the input {}; write the result to a new file",
        output.display(),
        input.display()
    )));
}

fn handle_review_queue_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("review-queue takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = collect_review_queue(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize review queue: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", report.profile);
    if report.entries.is_empty()
    {
        println!("no packages awaiting review");
        return Ok(());
    }
    println!("{} package(s) awaiting review", report.entries.len());
    for entry in &report.entries
    {
        println!();
        let shadow_note = match &entry.shadowed_by
        {
            Some(winner) =>
            {
                format!(" [fully shadowed by {winner}: approving installs nothing]")
            }
            None => String::new(),
        };
        println!(
            "{} ({}, {} root(s), {} step(s)){shadow_note}",
            entry.id,
            entry.shape.as_deref().unwrap_or("unknown shape"),
            entry.roots.len(),
            entry.manual_steps
        );
        for root in &entry.roots
        {
            let note = if root.runtime_file
            {
                " [runtime-layer file: a run never copies it]"
            }
            else
            {
                ""
            };
            println!(
                "  {} -> {} ({}){note}",
                root.source, root.target, root.kind
            );
        }
        println!("  approve: sa-mod-manager {}", entry.approve);
    }
    return Ok(());
}
/// CLI list defaults and the target-list display bound.
const DEFAULT_COMMAND_LIMIT: usize = 100;
const TARGET_LIST_LIMIT: usize = 10;


fn handle_doctor_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut strict = false;
    let mut show_suppressed = false;
    let mut fix = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--strict" => strict = true,
            "--show-suppressed" => show_suppressed = true,
            "--fix" => fix = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if fix
    {
        // The safe fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !sa_install
        {
            println!("no SA-specific safe fixes apply to this install");
        }
        else
        {
            let run_lock = acquire_run_lock(&game_root)?;
            apply_sa_safe_fixes(&game_root, &run_lock)?;
        }
    }
    let report = collect_doctor_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize doctor report: {err}")))?;
        println!("{text}");
    }
    else
    {
        report.print_text(show_suppressed);
    }
    std::process::exit(report.exit_code(strict));
}


/// Apply the SA-specific safe fixes while the run lock is held.
fn apply_sa_safe_fixes(game_root: &Path, run_lock: &RunLock) -> Result<(), AppError>
{
    let profile = read_active_profile(game_root);
    let fixes = apply_safe_doctor_fixes(game_root, &profile, run_lock)?;
    if let Some(journal) = &fixes.prune_journal
    {
        println!("fixed: pruned stale ModLoader profiles (journal {})", journal.display());
    }
    if fixes.fixed.is_empty() && fixes.removed_profiles.is_empty()
    {
        println!("no safe doctor fixes were needed");
    }
    for line in fixes.fixed
    {
        println!("fixed: {line}");
    }
    return Ok(());
}
fn handle_compat_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut fix = false;
    let mut game_root = None;
    let mut profile = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--fix" => fix = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if fix
    {
        // The catalog describes SA semantics; other adapters have no rules yet.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(true);
        if !sa_install
        {
            println!("no SA-specific compatibility fixes apply to this install");
            return Ok(());
        }
        let fixed = apply_compat_fixes(&game_root, &profile)?;
        if fixed.is_empty()
        {
            println!("no safe compatibility fixes to apply");
        }
        for line in fixed
        {
            println!("fixed: {line}");
        }
        return Ok(());
    }
    let findings = check_profile_compat(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&findings)
            .map_err(|err| AppError::Tool(format!("serialize compatibility findings: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("compat: {profile}");
    if findings.is_empty()
    {
        println!("  no semantic findings");
    }
    for finding in findings
    {
        println!("[{}] {}: {}", finding.severity, finding.rule, finding.message);
        for evidence in finding.evidence
        {
            println!("  {evidence}");
        }
    }
    return Ok(());
}

/// How many shared external-tool targets the text report prints before
/// pointing at `--json` for the rest.
const MANUAL_STEP_TARGETS_SHOWN: usize = 25;

fn handle_conflicts_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut diff = false;
    let mut by_mod = false;
    let mut assets = false;
    let mut limit = DEFAULT_COMMAND_LIMIT;
    let mut lines: Option<usize> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--by-mod" => by_mod = true,
            "--assets" => assets = true,
            "--limit" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--limit needs a number"))?;
                limit = value.trim().parse::<usize>().map_err(|err| {
                    usage_error(&format!("--limit needs a whole number of conflict entries: {err}"))
                })?;
            }
            "--lines" => lines = Some(parse_line_limit(&mut iter)?),
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("conflicts takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    if lines.is_some() && !diff
    {
        return Err(usage_error("--lines only applies with --diff"));
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if assets
    {
        if diff || by_mod
        {
            return Err(usage_error(
                "--assets cannot be combined with --diff or --by-mod",
            ));
        }
        let conflicts = collect_profile_conflicts(&game_root, &profile)?;
        let adapter = discover_install_at(&game_root).map(|install| install.adapter);
        let groups = group_conflicts_by_asset_family(adapter, &conflicts);
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "asset_targets": groups.values().map(Vec::len).sum::<usize>(),
                "families": groups,
            }))
            .map_err(|err| AppError::Tool(format!("serialize asset conflicts: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!("profile: {profile}");
        println!(
            "{} contested asset target(s)",
            groups.values().map(Vec::len).sum::<usize>()
        );
        for (family, targets) in &groups
        {
            println!("  {family}: {} target(s)", targets.len());
            for target in targets.iter().take(TARGET_LIST_LIMIT)
            {
                println!("    {target}");
            }
            if targets.len() > TARGET_LIST_LIMIT
            {
                println!("    … and {} more", targets.len() - TARGET_LIST_LIMIT);
            }
        }
        if groups.is_empty()
        {
            println!(
                "no file conflicts in a declared asset family; config and external-tool conflicts are reported by `conflicts` and `conflicts --diff`"
            );
        }
        return Ok(());
    }
    if by_mod
    {
        let summary = collect_mod_conflict_summary(&game_root, &profile)?;
        if json
        {
            let text = serde_json::to_string_pretty(&summary)
                .map_err(|err| AppError::Tool(format!("serialize conflict summary: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_mod_conflict_summary(&profile, &summary);
        return Ok(());
    }
    if diff
    {
        let report = collect_conflict_differences(&game_root, &profile, limit)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize conflict diff: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_conflict_differences(&report, lines);
        return Ok(());
    }
    let conflicts = collect_profile_conflicts(&game_root, &profile)?;
    let collisions = collect_manual_step_collisions(&game_root, &profile)?;
    let step_targets = collect_manual_step_targets(&game_root, &profile)?;
    let cross_kind = collect_cross_kind_collisions(&game_root, &profile)?;
    let bootstrap = collect_bootstrap_collisions(&game_root, &profile)?;
    let modloader = collect_profile_modloader_conflicts(&game_root, &profile)?;
    if json
    {
        // One document for the whole conflict picture: copied-file conflicts,
        // external-tool steps two mods would both apply, the game files those
        // packages declare they write, files a copy and a step both claim, and
        // runtime-layer files more than one mod ships.
        let document = serde_json::json!({
            "profile": profile,
            "conflicts": conflicts,
            "manual_step_collisions": collisions,
            "manual_step_targets": step_targets.targets,
            "unreadable_manual_steps": step_targets.unreadable,
            "cross_kind_collisions": cross_kind,
            "bootstrap_collisions": bootstrap,
            "modloader_conflicts": modloader,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize conflicts: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if conflicts.is_empty() && modloader.is_empty()
    {
        println!("no file conflicts in profile {profile}");
    }
    else if conflicts.is_empty()
    {
        println!("profile: {profile}");
    }
    else
    {
        println!("profile: {profile}");
        let protected = conflicts
            .iter()
            .filter(|conflict| conflict.protected.is_some())
            .count();
        let documentation = conflicts
            .iter()
            .filter(|conflict| conflict.documentation)
            .count();
        let functional = conflicts.len().saturating_sub(protected + documentation);
        println!(
            "{functional} file conflict(s) ({protected} protected, {documentation} documentation-only):"
        );
        for conflict in &conflicts
        {
            let winner = if conflict.winner.is_empty() {
                "none (winner override)".to_string()
            } else {
                conflict.winner.clone()
            };
            let override_note = conflict
                .winner_override
                .as_ref()
                .map(|over| format!(" [override: {over}]"))
                .unwrap_or_default();
            let protected_note = conflict
                .protected
                .as_deref()
                .map(|kind| format!(" [protected: {kind}; a run never copies it]"))
                .unwrap_or_default();
            let documentation_note = if conflict.documentation {
                " [documentation-only; no functional effect]"
            } else {
                ""
            };
            println!(
                "  {} -> winner {winner}{override_note} (providers: {}){}{protected_note}{documentation_note}",
                if conflict.target.is_empty() {
                    "(game root)"
                } else {
                    conflict.target.as_str()
                },
                conflict.providers.join(", "),
                if conflict.mergeable { " [mergeable]" } else { "" }
            );
        }
    }
    if !collisions.is_empty()
    {
        println!(
            "{} external-tool step path(s) are shared by more than one mod (apply one):",
            collisions.len()
        );
        for collision in &collisions
        {
            println!(
                "  {} (providers: {})",
                collision.path,
                collision.providers.join(", ")
            );
        }
    }
    print_modloader_asset_conflicts(&modloader);
    print_shared_non_file_conflicts(&cross_kind, &bootstrap);
    if !step_targets.unreadable.is_empty()
    {
        println!(
            "{} external-tool manifest(s) could not be read:",
            step_targets.unreadable.len()
        );
        for manifest in step_targets
            .unreadable
            .iter()
            .take(MANUAL_STEP_TARGETS_SHOWN)
        {
            println!("  {manifest}");
        }
    }
    if !step_targets.targets.is_empty()
    {
        let undecided = step_targets
            .targets
            .iter()
            .filter(|target| target.chosen.is_none())
            .count();
        println!(
            "{} external-tool target(s) are written by more than one mod ({undecided} undecided):",
            step_targets.targets.len()
        );
        for target in step_targets.targets.iter().take(MANUAL_STEP_TARGETS_SHOWN)
        {
            let chosen = target
                .chosen
                .as_deref()
                .map(|chosen| format!(" (apply: {chosen})"))
                .unwrap_or_default();
            println!(
                "  {} (providers: {}){chosen}",
                target.target,
                target.providers.join(", ")
            );
        }
        let hidden = step_targets
            .targets
            .len()
            .saturating_sub(MANUAL_STEP_TARGETS_SHOWN);
        if hidden > 0
        {
            println!("  ... and {hidden} more (see `conflicts --json`)");
        }
    }
    return Ok(());
}

/// Read `--lines N`: a positive count of line differences printed per target.
fn parse_line_limit(iter: &mut impl Iterator<Item = String>) -> Result<usize, AppError>
{
    let value = iter
        .next()
        .ok_or_else(|| usage_error("--lines needs a number"))?;
    let parsed = value
        .trim()
        .parse::<usize>()
        .map_err(|err| usage_error(&format!("--lines needs a whole number of line differences: {err}")))?;
    if parsed == 0
    {
        return Err(usage_error("--lines needs a number of at least 1"));
    }
    return Ok(parsed);
}

fn print_load_order_body(
    order: &[OrderedMod],
    constraints: &[ConstraintReport],
    cycle: &[String],
)
{
    if order.is_empty()
    {
        println!("no enabled mods");
    }
    else
    {
        println!("order ({} mod(s)):", order.len());
        for entry in order
        {
            let moved = if entry.current_order == entry.suggested_order {
                String::new()
            } else {
                format!(" (was {})", entry.current_order)
            };
            println!("  {:>3}  {}{moved}", entry.suggested_order, entry.id);
        }
    }
    if !constraints.is_empty()
    {
        println!("constraints:");
        for constraint in constraints
        {
            println!(
                "  [{}] {} before {} — {} ({}; {})",
                constraint.status,
                constraint.before,
                constraint.after,
                constraint.reason,
                constraint.source,
                constraint.evidence
            );
        }
    }
    if !cycle.is_empty()
    {
        println!("cycle: {}", cycle.join(", "));
    }
}

fn handle_explain_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut diff = false;
    let mut patch_template = false;
    let mut lines: Option<usize> = None;
    let mut game_root = None;
    let mut profile = None;
    let mut query = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--lines" => lines = Some(parse_line_limit(&mut iter)?),
            "--patch-template" =>
            {
                patch_template = true;
                diff = true;
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => query = Some(other.to_string()),
        }
    }
    let Some(query) = query else {
        return Err(usage_error("explain requires a target or file name"));
    };
    if lines.is_some() && !diff
    {
        return Err(usage_error("--lines only applies with --diff"));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let explanation = explain_target_with_diff(
        &game_root,
        &profile,
        &query,
        if diff
        {
            DifferenceDetail::Include
        }
        else
        {
            DifferenceDetail::Omit
        },
    )?;
    if patch_template
    {
        // A portable patch document that keeps each losing provider's values;
        // `profile-import-patches` reads this exact shape.
        let mut patches = serde_json::Map::new();
        for target in &explanation.matches
        {
            let document = patch_template_for_target(&target.target, &target.differences);
            if let Some(operations) = document
                .get("patches")
                .and_then(|patches| patches.get(&target.target))
                .filter(|operations| {
                    operations
                        .as_array()
                        .map(|operations| !operations.is_empty())
                        .unwrap_or(false)
                })
            {
                patches.insert(target.target.clone(), operations.clone());
            }
        }
        let document = serde_json::json!({
            "version": 1,
            "patches": patches,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize patch template: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if json
    {
        let text = serde_json::to_string_pretty(&explanation)
            .map_err(|err| AppError::Tool(format!("serialize explanation: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("query: {}", explanation.query);
    println!("profile: {}", explanation.profile);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if explanation.matches.is_empty()
        && explanation.external_matches.is_empty()
        && explanation.cross_kind.is_empty()
        && explanation.bootstrap_matches.is_empty()
    {
        println!("no content target matched");
    }
    if !explanation.cross_kind.is_empty()
    {
        println!("copied and also written by an external-tool step:");
        for collision in &explanation.cross_kind
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
    }
    if !explanation.bootstrap_matches.is_empty()
    {
        println!("duplicated runtime/bootstrap files:");
        for collision in &explanation.bootstrap_matches
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
    if !explanation.external_matches.is_empty()
    {
        println!("external-tool targets:");
        for target in &explanation.external_matches
        {
            let chosen = target
                .chosen
                .as_deref()
                .map(|chosen| format!(" [apply: {chosen}]"))
                .unwrap_or_default();
            println!(
                "  {} (providers: {}){chosen}",
                target.target,
                target.providers.join(", ")
            );
        }
    }
    for target in explanation.matches
    {
        let winner = if target.winner.is_empty() {
            "none (winner override)".to_string()
        } else {
            target.winner.clone()
        };
        let override_note = target
            .winner_override
            .as_ref()
            .map(|over| format!(" [override: {over}]"))
            .unwrap_or_default();
        let protected_note = target
            .protected
            .as_deref()
            .map(|kind| format!(" protected={kind} (a run never copies it)"))
            .unwrap_or_default();
        let documentation_note = if target.documentation {
            " documentation-only"
        } else {
            ""
        };
        println!(
            "{} [{}] winner={winner}{override_note} mergeable={}{protected_note}{documentation_note}",
            target.target, target.category, target.mergeable
        );
        for provider in target.providers
        {
            let folder = provider
                .modloader_folder
                .as_deref()
                .unwrap_or("(not modloader)");
            let priority = provider
                .modloader_priority
                .map(|priority| priority.to_string())
                .unwrap_or_else(|| "-".to_string());
            println!(
                "  {} load={} folder={} priority={}",
                provider.mod_id, provider.load_order, folder, priority
            );
        }
        for difference in target.differences
        {
            let source = difference.source.as_deref().unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines, lines);
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty()
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
    for conflict in &explanation.modloader_conflicts
    {
        let contenders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        println!(
            "ModLoader loads {} from {} (by priority: {})",
            conflict.asset,
            conflict.winner(),
            contenders.join(", ")
        );
    }
    for asset in &explanation.modloader_ignored
    {
        println!("ModLoader loads {asset} from no mod folder: the profile ignores it (IgnoreFiles)");
    }
    return Ok(());
}

fn handle_oiv_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("oiv needs a subcommand: inspect or export"))?;
    return match subcommand.as_str()
    {
        "inspect" => handle_oiv_inspect_command(iter.collect()),
        "export" => handle_oiv_export_command(iter.collect()),
        other => Err(usage_error(&format!(
            "unknown oiv subcommand `{other}`; expected `inspect` or `export`"
        ))),
    };
}

fn handle_oiv_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut path: Option<PathBuf> = None;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if path.is_some()
                {
                    return Err(usage_error("oiv inspect takes exactly one package path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("oiv inspect needs a package path"))?;
    let package = inspect_oiv_package(&path)?;
    if json
    {
        let text = serde_json::to_string_pretty(&package)
            .map_err(|err| AppError::Tool(format!("serialize OpenIV package: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("package: {}", package.package);
    if let Some(name) = &package.name
    {
        println!("name: {name}");
    }
    if let Some(version) = &package.version
    {
        println!("version: {version}");
    }
    if let Some(author) = &package.author
    {
        println!("author: {author}");
    }
    println!("{} install target(s):", package.targets.len());
    for target in &package.targets
    {
        println!("  {} :: {}", target.archive, target.destination);
    }
    return Ok(());
}

fn handle_oiv_export_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let mut mod_id: Option<String> = None;
    let mut archive: Option<String> = None;
    let mut destination = String::new();
    let mut source_subdir: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut includes: Vec<String> = Vec::new();
    let mut all_files = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--archive" => {
                archive = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--archive requires an .rpf path"))?,
                );
            }
            "--dest" => {
                destination = iter
                    .next()
                    .ok_or_else(|| usage_error("--dest requires a path inside the archive"))?;
            }
            "--source" => {
                source_subdir = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source requires a mod-relative folder"))?,
                );
            }
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a folder"))?,
                ));
            }
            "--include" => {
                includes.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--include requires an extension or file name"))?,
                );
            }
            "--all-files" => all_files = true,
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
                if mod_id.is_some()
                {
                    return Err(usage_error("oiv export takes exactly one mod id"));
                }
                mod_id = Some(other.to_string());
            }
        }
    }
    let mod_id = mod_id.ok_or_else(|| usage_error("oiv export needs a mod id"))?;
    let archive = archive.ok_or_else(|| usage_error("oiv export needs --archive <path.rpf>"))?;
    let path = export_oiv(OivExportRequest {
        game_root: &game_root,
        mod_id: &mod_id,
        archive: &archive,
        destination: &destination,
        source_subdir: source_subdir.as_deref(),
        output: output.as_deref(),
        includes: &includes,
        all_files,
    })?;
    println!("oiv package: {}", path.display());
    println!("apply it manually in OpenIV; the manager did not touch the game.");
    return Ok(());
}

/// Apply one conflict-pair decision: the losing mod is moved immediately after
/// the winning one, so its copies win their shared files on the next run.
fn handle_conflict_prefer_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let winner = cursor.required("winning mod id")?;
    let loser = cursor.required("losing mod id")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    match prefer_conflict_copy(&game_root, &profile, &winner, &loser)?
    {
        ConflictPreference::Moved => println!("profile {profile}: {loser} now loads after {winner}, so its copies win"),
        ConflictPreference::AlreadyLoadsAfter => println!(
            "profile {profile}: {loser} already loaded after {winner}, so its copies already won; to make {winner}'s copies win, run `conflict-prefer {profile} {loser} {winner}`"
        ),
    }
    return Ok(());
}

fn handle_mod_repair_package_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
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
                if id.is_some()
                {
                    return Err(usage_error("mod repair-package takes one mod id"));
                }
                id = Some(safe_name(other));
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod repair-package needs a mod id"))?;
    let repaired = repair_mod_config_package(&game_root, &id)?;
    println!("mod {id}: package path repaired to {}", repaired.display());
    return Ok(());
}

fn handle_preflight_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut force = false;
    let mut json = false;
    let mut verify_tree = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--json" => json = true,
            "--verify" => verify_tree = true,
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
                    return Err(usage_error("preflight takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let outcome = preflight_profile_verified(&game_root, &profile, ForceMode::from_force(force), if verify_tree { HashDepth::Full } else { HashDepth::Quick })?;
    if json
    {
        let document = serde_json::json!({
            "profile": profile,
            "blockers": outcome.blockers,
            "warnings": outcome.warnings,
            "overrides": outcome.overrides,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preflight: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("preflight: {profile}");
        if outcome.blockers.is_empty()
        {
            println!("blockers: none");
        }
        else
        {
            println!("blockers:");
            for blocker in &outcome.blockers
            {
                println!("  - {blocker}");
            }
        }
        if !outcome.warnings.is_empty()
        {
            println!("warnings:");
            for warning in &outcome.warnings
            {
                println!("  - {warning}");
            }
        }
        if !outcome.overrides.is_empty()
        {
            println!("overrides (--force):");
            for line in &outcome.overrides
            {
                println!("  - {line}");
            }
        }
    }
    if outcome.is_blocked()
    {
        return Err(AppError::Usage(outcome.blocker_message()));
    }
    return Ok(());
}

fn handle_profile_for_save_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
                if save.is_some()
                {
                    return Err(usage_error("profile-for-save takes one save name or path"));
                }
                save = Some(other.to_string());
            }
        }
    }
    let save = save.ok_or_else(|| usage_error("profile-for-save needs a save name or path"))?;
    let record = profile_for_save(&game_root, &save);
    if json
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save profile: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return match record
    {
        Some(record) => print_save_profile_record(&record),
        None => {
            println!("no recorded run produced save `{save}`");
            println!("Try `reconstruct --save <path> --mod-roots <folders>` for timestamp inference.");
            Ok(())
        }
    };
}

/// Print a recorded save profile as a human-readable block.
fn print_save_profile_record(record: &SaveProfileRecord) -> Result<(), AppError>
{
    println!("save    : {}", record.save);
    println!("profile : {}", record.profile);
    if !record.journal.is_empty()
    {
        println!("journal : {}", record.journal);
    }
    if let Some(snapshot) = &record.snapshot
    {
        println!("snapshot: {snapshot}");
    }
    if record.mtime_unix > 0
    {
        println!("mtime   : {}", human_datetime(record.mtime_unix));
    }
    return Ok(());
}

/// List the manager trash batches, as JSON or a human list.
fn print_trash_list(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let batches = list_trash(game_root)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&batches)
            .map_err(|err| AppError::Tool(format!("serialize trash: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if batches.is_empty()
    {
        println!("trash is empty");
    }
    for batch in batches
    {
        println!(
            "{}  {}  {} file(s)  {}",
            batch.name,
            human_datetime(batch.created_unix),
            batch.entries.len(),
            human_bytes(batch.bytes)
        );
        for entry in &batch.entries
        {
            println!("  {}", entry.original);
        }
    }
    return Ok(());
}

/// Restore one batch, refusing before moving anything if a destination exists
/// and the user did not ask to replace it.
fn restore_trash_command(
    game_root: &Path,
    batch: Option<String>,
    force: ForceMode,
) -> Result<(), AppError>
{
    let batch = batch.ok_or_else(|| usage_error("trash restore needs a batch name"))?;
    let _lock = acquire_run_lock(game_root)?;
    let restored = restore_trash(game_root, &batch, force)?;
    println!("restored {restored} item(s) from {batch}");
    return Ok(());
}

fn empty_trash_command(
    game_root: &Path,
    days: Option<u64>,
    confirmed: Confirmation,
) -> Result<(), AppError>
{
    if !confirmed.is_confirmed()
    {
        return Err(usage_error("trash empty is permanent; re-run with --yes"));
    }
    // Emptying the trash takes the run lock itself.
    let (batches, bytes) = empty_trash(game_root, days)?;
    println!("emptied {batches} batch(es), freed {}", human_bytes(bytes));
    return Ok(());
}

fn handle_reconstruct_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut save: Option<String> = None;
    let mut roots = Vec::new();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--save" => {
                save = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save requires a save name or path"))?,
                );
            }
            "--mod-roots" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--mod-roots requires a path-separated list"))?;
                roots.extend(env::split_paths(&value));
            }
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let save = save.ok_or_else(|| usage_error("reconstruct needs --save <name-or-path>"))?;
    if roots.is_empty()
    {
        roots = default_mod_roots();
    }
    if roots.is_empty()
    {
        return Err(usage_error(
            "no mod roots; pass --mod-roots <a;b> or set mod_roots in the config",
        ));
    }
    let reconstruction = reconstruct_save(&game_root, &save, &roots)?;
    if json
    {
        let text = serde_json::to_string_pretty(&reconstruction)
            .map_err(|err| AppError::Tool(format!("serialize reconstruction: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("save : {}", reconstruction.save);
    println!("mtime: {}", human_datetime(reconstruction.save_mtime_unix));
    match &reconstruction.known_profile
    {
        Some(record) => println!("recorded profile: {} ({})", record.profile, record.journal),
        None => println!("recorded profile: none"),
    }
    println!();
    println!("Archives modified at or before the save, closest first.");
    println!("This is timestamp inference, not a record of what the save saw.");
    if reconstruction.candidates.is_empty()
    {
        println!("  (no candidate archives under the given roots)");
    }
    for candidate in &reconstruction.candidates
    {
        println!(
            "  {:<6} {}  ({} before save)",
            candidate.confidence,
            candidate.archive,
            human_bytes(candidate.delta_seconds)
        );
    }
    return Ok(());
}

fn handle_modloader_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "prune".to_string());
    let mut dry_run = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if subcommand != "prune"
    {
        return Err(usage_error(&format!(
            "unknown modloader subcommand `{subcommand}`; expected prune"
        )));
    }
    // Held before modloader.ini is read, so a run cannot deploy its own copy
    // between this read and the rewrite; a dry run writes nothing.
    let run_lock = if dry_run
    {
        None
    }
    else
    {
        Some(acquire_run_lock(&game_root)?)
    };
    let prune = prune_stale_managed_profiles(&game_root)?;
    if prune.removed_profiles.is_empty() && !prune.reset_active_profile
    {
        println!("modloader.ini has no stale managed profiles");
        return Ok(());
    }
    for profile in &prune.removed_profiles
    {
        println!("remove stale section: {profile}");
    }
    if prune.reset_active_profile
    {
        println!("reset [Folder.Config] Profile to Default (managed profile no longer exists)");
    }
    let Some(run_lock) = run_lock
    else
    {
        println!("dry run: modloader.ini not changed");
        return Ok(());
    };
    let content = prune
        .rendered
        .ok_or_else(|| AppError::Tool("prune produced no content".to_string()))?;
    let ini = game_root.join("modloader").join("modloader.ini");
    let journal = rewrite_game_file_journaled(
        &run_lock,
        GameFileRewrite {
            game_root: &game_root,
            path: &ini,
            content: &content,
            description: "modloader-prune",
        },
    )?;
    println!("rewrote: {}", ini.display());
    println!("journal: {}", journal.display());
    println!("restore with: cleanup-run {}", journal.display());
    return Ok(());
}

fn handle_baseline_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "diff".to_string());
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    return match subcommand.as_str()
    {
        "create" => {
            let (path, count) = create_baseline(&game_root)?;
            println!("baseline: {} ({count} file(s))", path.display());
            Ok(())
        }
        "diff" => print_baseline_diff(&game_root, OutputMode::from_json(json)),

        other => Err(usage_error(&format!(
            "unknown baseline subcommand `{other}`; expected create or diff"
        ))),
    };
}

/// Print the current baseline difference, as JSON or a human list.
fn print_baseline_diff(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{

    let Some(diff) = diff_baseline(game_root)? else {
        println!("no baseline yet; run `baseline create`");
        return Ok(());
    };
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&diff)
            .map_err(|err| AppError::Tool(format!("serialize baseline diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "baseline {} file(s), {} unchanged, {} changed, {} missing",
        diff.baseline_files,
        diff.unchanged,
        diff.changed.len(),
        diff.missing.len()
    );
    for path in &diff.changed
    {
        println!("  changed {path}");
    }
    for path in &diff.missing
    {
        println!("  missing {path}");
    }
    return Ok(());

}

#[cfg(test)]
mod modloader_prune_tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    #[test]
    fn modloader_prune_waits_for_a_live_run()
    {
        // A managed launch holds the run lock while the game runs, so nothing
        // else rewrites the files the run deployed. `modloader prune` rewrote
        // modloader.ini without taking it; when the game closed, the run's
        // rollback found modloader.ini changed under it, refused to restore
        // anything, and left the game folder modded.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-modloader-prune-locked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let ini = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        let original = "[Folder.Config]\nProfile = Default\n[Profiles.SAMM_gone.Priority]\nA = 1\n";
        fs::write(&ini, original).fixture("write fixture");
        let arguments = vec![
            "prune".to_string(),
            GAME_FLAG.to_string(),
            root.display().to_string(),
        ];

        let live_run = acquire_run_lock(&root).fixture("a run is live");
        let refused = handle_modloader_command(arguments.clone());
        assert!(refused.is_err(), "prune waits for the live run");
        assert_eq!(fs::read_to_string(&ini).fixture("read ini"), original, "modloader.ini is untouched");
        drop(live_run);

        handle_modloader_command(arguments).fixture("prune once the run ends");
        assert!(!fs::read_to_string(&ini).fixture("read ini").contains("SAMM_gone"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}

fn handle_trash_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "list".to_string());
    let mut restore_batch: Option<String> = None;
    let mut force = false;
    let mut yes = false;
    let mut days: Option<u64> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            "--json" => json = true,
            "--days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--days requires a number"))?;
                days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|err| usage_error(&format!("--days requires a number: {err}")))?,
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
                if restore_batch.is_some()
                {
                    return Err(usage_error("trash restore takes one batch name"));
                }
                restore_batch = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "list" => print_trash_list(&game_root, OutputMode::from_json(json)),
        "restore" => restore_trash_command(&game_root, restore_batch, ForceMode::from_force(force)),
        "empty" => empty_trash_command(&game_root, days, Confirmation::from_yes(yes)),
        other => Err(usage_error(&format!(
            "unknown trash subcommand `{other}`; expected list, restore, or empty"
        ))),
    };
}
/// Byte sizes a CLI size accepts, and a percentage scale for confidence.
const KIB: u64 = 1024;
const MIB: u64 = KIB * 1024;
const GIB: u64 = MIB * 1024;
const TIB: u64 = GIB * 1024;
const PERCENT: f32 = 100.0;
/// Argument-count and index vocabulary for the save-set verbs.
const TWO_ARGUMENTS: usize = 2;
const THREE_ARGUMENTS: usize = 3;
const THIRD_ARGUMENT_INDEX: usize = 2;
fn handle_garbage_collection_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut options = GcOptions::default();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep requires a count"))?;
                options.keep = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--keep requires a non-negative integer: {err}")))?;
            }
            "--max-bytes" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-bytes requires a size (e.g. 20gb)"))?;
                options.max_bytes = Some(parse_size(&value)?);
            }
            "--max-age-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--max-age-days requires a number"))?;
                options.max_age_days = Some(
                    value
                        .parse::<u64>()
                        .map_err(|err| usage_error(&format!("--max-age-days requires a number: {err}")))?,
                );
            }
            "--trash-retention-days" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--trash-retention-days requires a number"))?;
                options.trash_retention_days = value
                    .parse::<u64>()
                    .map_err(|err| usage_error(&format!("--trash-retention-days requires a number: {err}")))?;
            }
            "--permanent" => options.trash = false,
            "--dry-run" => options.dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let _run_lock = if options.dry_run {
        None
    } else {
        Some(acquire_run_lock(&game_root)?)
    };
    let report = run_gc_with(&game_root, &options)?;
    if json
    {
        let document = serde_json::json!({
            "dry_run": options.dry_run,
            "keep": options.keep,
            "max_bytes": options.max_bytes,
            "max_age_days": options.max_age_days,
            "trash": options.trash,
            "journals": report.journals.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backups": report.backups.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "staging": report.staging.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "orphan_sources": report.orphan_sources.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "local_packages": report.local_packages.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "backup_store": report.backup_store.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "trash_batches": report.trash_batches.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            "freed_bytes": report.freed_bytes,
            "expired_trash_bytes": report.expired_trash_bytes,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize gc: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if report.is_empty()
    {
        println!("nothing to collect");
    }
    else
    {
        println!(
            "{}: {}",
            if options.dry_run { "would free" } else { "freed" },
            report.summary()
        );
        for path in &report.journals
        {
            println!("  journal {}", path.display());
        }
        for path in &report.backups
        {
            println!("  backup  {}", path.display());
        }
        for path in &report.staging
        {
            println!("  staging {}", path.display());
        }
        for path in &report.orphan_sources
        {
            println!("  source  {}", path.display());
        }
        for path in &report.local_packages
        {
            println!("  local   {}", path.display());
        }
        for path in &report.backup_store
        {
            println!("  store   {}", path.display());
        }
        for batch in &report.trash_batches
        {
            println!("  trash   {}", batch.display());
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if options.trash && !options.dry_run && !report.trash_batches.is_empty()
        {
            println!("restore with `trash restore <batch>`; old trash expires after {} day(s)", options.trash_retention_days);
        }
    }
    return Ok(());
}

/// Parse `10`, `512mb`, `20gb`, or `1tb` (case-insensitive) into bytes.
fn parse_size(value: &str) -> Result<u64, AppError>
{
    let lower = value.trim().to_ascii_lowercase();
    let (number, multiplier) = if let Some(number) = lower.strip_suffix("tb")
    {
        (number, TIB)
    }
    else if let Some(number) = lower.strip_suffix("gb")
    {
        (number, GIB)
    }
    else if let Some(number) = lower.strip_suffix("mb")
    {
        (number, MIB)
    }
    else if let Some(number) = lower.strip_suffix("kb")
    {
        (number, KIB)
    }
    else
    {
        (lower.as_str(), 1u64)
    };
    let parsed = number
        .trim()
        .parse::<f64>()
        .map_err(|err| usage_error(&format!("--max-bytes requires a size such as 20gb: {err}")))?;
    if !parsed.is_finite() || parsed < 0.0
    {
        return Err(usage_error("--max-bytes requires a non-negative size"));
    }
    return Ok((parsed * multiplier as f64) as u64);
}

fn handle_wrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("wrap needs a subcommand; try `wrap export <mod-id>`"))?;
    if subcommand != "export"
    {
        return Err(usage_error(&format!(
            "unknown wrap subcommand `{subcommand}`; expected export"
        )));
    }
    let mut id: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a path"))?,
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
                if id.is_some()
                {
                    return Err(usage_error("wrap export takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("wrap export needs a mod id"))?;
    let path = export_wrap(&game_root, &id, output.as_deref())?;
    println!("wrap: {}", path.display());
    return Ok(());
}

fn handle_mod_list_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let mods = list_imported_mods(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&mods)
            .map_err(|err| AppError::Tool(format!("serialize mods: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if mods.is_empty()
    {
        println!("no imported mods");
        return Ok(());
    }
    for item in mods
    {
        println!(
            "{:<64} {:<16} {:<10} {} root(s)  {}",
            format!("{} [{}]", item.display.title, item.id),
            item.shape.as_deref().unwrap_or("-"),
            item.review.as_deref().unwrap_or("-"),
            item.roots.len(),
            if item.profiles.is_empty() {
                "(no profile)".to_string()
            } else {
                item.profiles.join(", ")
            }
        );
        if let Some(summary) = item.display.summary.as_deref()
        {
            println!("    {summary}");
        }
    }
    return Ok(());
}

fn handle_mod_info_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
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
                if id.is_some()
                {
                    return Err(usage_error("mod info takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod info needs a mod id"))?;
    let Some(item) = inspect_imported_mod(&game_root, &id)? else {
        return Err(AppError::Usage(format!("no imported mod `{id}`")));
    };
    if json
    {
        let text = serde_json::to_string_pretty(&item)
            .map_err(|err| AppError::Tool(format!("serialize mod: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("name    : {}", item.display.title);
    println!("id      : {}", item.id);
    if let Some(author) = item.display.author.as_deref()
    {
        println!("author  : {author}");
    }
    if let Some(version) = item.display.version.as_deref()
    {
        println!("version : {version}");
    }
    if let Some(page) = item.display.page_url.as_deref()
    {
        println!("page    : {page}");
    }
    if let Some(summary) = item.display.summary.as_deref()
    {
        println!("summary : {summary}");
    }
    println!("package : {}", item.package);
    if let Some(source) = &item.source_root
    {
        println!("library : {source}");
    }
    println!("shape   : {}", item.shape.as_deref().unwrap_or("(unknown)"));
    println!("review  : {}", item.review.as_deref().unwrap_or("(none)"));
    if let Some(files) = item.import_files
    {
        println!(
            "import  : {files} file(s), {}",
            item.import_bytes
                .map(human_bytes)
                .unwrap_or_else(|| "unknown".to_string())
        );
    }
    println!(
        "profiles: {}",
        if item.profiles.is_empty() {
            "(none)".to_string()
        } else {
            item.profiles.join(", ")
        }
    );
    for metadata in &item.package_metadata
    {
        let screenshot = metadata
            .screenshot
            .as_deref()
            .map(|screenshot| format!(" screenshot={screenshot}"))
            .unwrap_or_default();
        println!(
            "metadata: {} id={} version={}{screenshot} ({} declared dependency/ordering entr(y/ies))",
            metadata.format,
            metadata.id.as_deref().unwrap_or("unknown"),
            metadata.version.as_deref().unwrap_or("unknown"),
            metadata.dependencies.len()
        );
    }
    if !item.available_options.is_empty()
    {
        println!(
            "option groups (choose one with `option {} <option> on`, or `--include` at import):",
            item.id
        );
        for line in option_tree_lines(&item.available_options)
        {
            println!("  {line}");
        }
        if item.included_options.is_empty()
        {
            println!("selected: none");
        }
        else
        {
            println!("selected: {}", item.included_options.join(", "));
        }
    }
    if !item.notes.is_empty()
    {
        println!("notes:");
        for note in item.notes.iter().take(MOD_INFO_NOTE_LIMIT)
        {
            println!("  {note}");
        }
        if item.notes.len() > MOD_INFO_NOTE_LIMIT
        {
            println!("  ... and {} more", item.notes.len() - MOD_INFO_NOTE_LIMIT);
        }
    }
    if !item.readme_conflicts.is_empty()
    {
        println!("readme-declared incompatibilities:");
        for conflict in &item.readme_conflicts
        {
            println!("  {} ({})", conflict.text, conflict.evidence);
        }
    }
    if !item.manual_payloads.is_empty()
    {
        println!("manual steps:");
        for payload in &item.manual_payloads
        {
            println!("  {} [{}] — {}", payload.path, payload.tool, payload.reason);
            if let Some(group) = &payload.choice_group
            {
                println!("    choice: {group} (apply one)");
            }
            if let Some(evidence) = &payload.readme_evidence
            {
                println!("    readme: {evidence}");
            }
            print_manual_step_targets(&item, &payload.path);
        }
    }
    if !item.unreadable_manual_steps.is_empty()
    {
        println!("unreadable external-tool manifests:");
        for path in &item.unreadable_manual_steps
        {
            println!("  {path}");
        }
    }
    for root in &item.roots
    {
        println!(
            "  {} -> {} ({}; {}{})",
            root.source,
            root.target,
            root.kind,
            if root.enabled { "enabled" } else { "disabled" },
            if root.optional { ", optional" } else { "" }
        );
    }
    return Ok(());
}

const MOD_INFO_NOTE_LIMIT: usize = 20;
/// How many declared game files the text mod-info prints per OpenIV step.
const MOD_INFO_TARGET_LIMIT: usize = 8;

/// Print the game files an external step declares it writes, capped so a large
/// package (they commonly declare a hundred targets) stays readable.
fn print_manual_step_targets(item: &ImportedMod, payload_path: &str)
{
    let step_targets: Vec<_> = item
        .step_targets
        .iter()
        .filter(|target| target.file == payload_path)
        .collect();
    if step_targets.is_empty()
    {
        return;
    }
    println!("    writes {} game file(s):", step_targets.len());
    for target in step_targets.iter().take(MOD_INFO_TARGET_LIMIT)
    {
        println!(
            "      {}",
            oiv_target_label(&target.archive, &target.destination)
        );
    }
    if step_targets.len() > MOD_INFO_TARGET_LIMIT
    {
        println!(
            "      ... and {} more",
            step_targets.len() - MOD_INFO_TARGET_LIMIT
        );
    }
}

fn handle_mod_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod needs a subcommand; try `mod list`"))?;
    match subcommand.as_str()
    {
        "list" => return handle_mod_list_command(iter.collect()),
        "info" => return handle_mod_info_command(iter.collect()),
        "version" => return handle_mod_version_command(iter.collect()),
        "versions" => return handle_mod_versions_command(iter.collect()),
        "rollback" => return handle_mod_rollback_command(iter.collect()),
        "compat" => return handle_mod_compat_command(iter.collect()),
        "repair-package" => return handle_mod_repair_package_command(iter.collect()),
        "display" => return handle_mod_display_command(iter.collect()),
        "refresh-metadata" => return handle_mod_refresh_metadata_command(iter.collect()),
        "remove" => {}
        other => {
            return Err(usage_error(&format!(
                "unknown mod subcommand `{other}`; expected list, info, or remove"
            )));
        }
    }
    let mut id: Option<String> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut keep_library = false;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--keep-library" => keep_library = true,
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
                if id.is_some()
                {
                    return Err(usage_error("mod remove takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod remove needs a mod id"))?;
    let plan = plan_mod_removal(&game_root, &id)?;
    println!("mod: {}", plan.id);
    if let Some(path) = &plan.config_dir
    {
        println!("  config : {}", path.display());
    }
    if let Some(path) = &plan.library_dir
    {
        println!(
            "  library: {}{}",
            path.display(),
            if keep_library { " (kept)" } else { "" }
        );
    }
    if !plan.profiles.is_empty()
    {
        println!("  profiles: {}", plan.profiles.join(", "));
    }
    println!("  bytes  : {}", human_bytes(plan.bytes));
    if let Some(files) = &plan.bootstrap_files
    {
        println!(
            "  bootstrap: {} file(s) installed in the game folder; `bootstrap-uninstall {}` must remove them first",
            files.len(),
            plan.id
        );
    }
    if !plan.unreadable_profiles.is_empty()
    {
        println!(
            "  warning: profile(s) {} could not be read; once repaired, remove `{}` from them if they list it",
            plan.unreadable_profiles.join(", "),
            plan.id
        );
    }
    if dry_run
    {
        println!("dry run: nothing removed");
        return Ok(());
    }
    if !yes
    {
        return Err(usage_error(
            "mod remove is destructive; re-run with --yes (or --dry-run to preview)",
        ));
    }
    let _run_lock = acquire_run_lock(&game_root)?;
    let removal = remove_mod(
        &game_root,
        &id,
        if keep_library
        {
            LibraryRetention::Keep
        }
        else
        {
            LibraryRetention::Discard
        },
    )?;
    println!("removed mod: {}", removal.id);
    return Ok(());
}

fn handle_emulator_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("emulator needs status, register or launch"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut id: Option<String> = None;
    let mut core_id: Option<String> = None;
    let mut executable: Option<String> = None;
    let mut launch_arguments: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut dry_run = false;
    let mut state: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--id" =>
            {
                id = Some(iter.next().ok_or_else(|| usage_error("--id needs a value"))?);
            }
            "--core" =>
            {
                core_id = Some(iter.next().ok_or_else(|| usage_error("--core needs a value"))?);
            }
            "--executable" =>
            {
                executable =
                    Some(iter.next().ok_or_else(|| usage_error("--executable needs a path"))?);
            }
            "--arg" =>
            {
                launch_arguments
                    .push(iter.next().ok_or_else(|| usage_error("--arg needs a value"))?);
            }
            "--note" =>
            {
                notes.push(iter.next().ok_or_else(|| usage_error("--note needs text"))?);
            }
            "--profile" =>
            {
                profile =
                    Some(iter.next().ok_or_else(|| usage_error("--profile needs an id"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if state.is_some()
                {
                    return Err(usage_error("emulator takes one positional argument"));
                }
                state = Some(PathBuf::from(other));
            }
        }
    }
    // Only launch previews. `register` took the flag and ignored it,
    // replacing the profile registered under the same id.
    if dry_run && subcommand != "launch"
    {
        return Err(usage_error(&format!(
            "emulator {subcommand} has no --dry-run; only `emulator launch` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "status" => print_emulator_status(&game_root, OutputMode::from_json(json)),

        "register" =>
        {
            let profile = register_emulator(
                &game_root,
                EmulatorProfile {
                    id: id.ok_or_else(|| usage_error("emulator register needs --id"))?,
                    core_id: core_id
                        .ok_or_else(|| usage_error("emulator register needs --core"))?,
                    executable: executable
                        .ok_or_else(|| usage_error("emulator register needs --executable"))?,
                    arguments: launch_arguments,
                    notes,
                },
            )?;
            if json
            {
                print_json_report(&profile)?;
            }
            else
            {
                println!(
                    "registered emulator profile {} (core {})",
                    profile.id, profile.core_id
                );
            }
            Ok(())
        }
        "launch" => launch_emulator_command(EmulatorLaunchOptions {
            game_root: &game_root,
            json,
            state,
            profile,
            dry_run,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown emulator subcommand `{other}`; expected status, register or launch"
            )))
        }
    };
}

/// Validate a state and launch its registered emulator.
struct EmulatorLaunchOptions<'a>
{
    game_root: &'a Path,
    json: bool,
    state: Option<PathBuf>,
    profile: Option<String>,
    dry_run: bool,
}

/// Report emulator profiles and detected cores.
fn print_emulator_status(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let profiles = read_emulator_profiles(&state_directory(game_root));
    let detected = detect_emulators();
    if json.is_json()
    {
        print_json_report(&serde_json::json!({
            "profiles": profiles,
            "detected": detected,
        }))?;
    }
    else
    {
        if profiles.is_empty()
        {
            println!("emulator profiles: none registered");
        }
        for profile in profiles
        {
            println!(
                "{}  core={} executable={}{}",
                profile.id,
                profile.core_id,
                profile.executable,
                if profile.is_passing_state() { " (passes {state})" } else { "" }
            );
        }
        if detected.is_empty()
        {
            println!("detected emulators: none in common paths");
        }
        for candidate in detected
        {
            println!(
                "detected: {} {} ({})",
                candidate.core_id, candidate.executable, candidate.source
            );
        }
    }
    return Ok(());

}

fn launch_emulator_command(options: EmulatorLaunchOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let state = options.state;
    let profile = options.profile;
    let dry_run = options.dry_run;
    let state =
        state.ok_or_else(|| usage_error("emulator launch needs a state path"))?;
    let report =
        launch_emulator_state(game_root, &state, profile.as_deref(), DryRun::from_dry_run(dry_run))?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("emulator: {}", report.executable);
        println!("profile : {}", report.profile);
        println!("core    : {}", report.core_id);
        println!("state   : {}", report.state);
        println!("sha256  : {}", report.state_sha256);
        println!("state loaded: {}", report.state_loaded);
        if let Some(pid) = report.pid
        {
            println!("pid     : {pid}");
        }
        if let Some(session) = report.session.as_deref()
        {
            println!("session : {session}");
        }
        for note in report.notes
        {
            println!("note: {note}");
        }
    }
    return Ok(());

}

/// Whether the Vortex listing includes site-extension archives.
#[derive(Clone, Copy)]
enum ExtensionScope
{
    Include,
    GameOnly,
}

impl ExtensionScope
{
    fn is_inclusive(self) -> bool
    {
        return matches!(self, ExtensionScope::Include);
    }
}

/// List Vortex downloads, optionally filtered to one game bucket.
fn print_vortex_downloads(
    game_root: &Path,
    json: OutputMode,
    extensions: ExtensionScope,
    vortex_game: Option<String>,
) -> Result<(), AppError>
{
    let include_extensions = extensions.is_inclusive();
    let downloads = list_vortex_downloads(include_extensions)?;
    let wanted = vortex_game
        .clone()
        .or_else(|| vortex_game_for_root(game_root).map(str::to_string));
    let downloads: Vec<VortexDownload> = downloads
        .into_iter()
        .filter(|download| {
            wanted
                .as_deref()
                .is_none_or(|wanted| is_vortex_game_match(&download.game_id, wanted))
        })
        .collect();
    if json.is_json()
    {
        print_json_report(&downloads)?;
    }
    else
    {
        if downloads.is_empty()
        {
            println!("no Vortex downloads matched");
        }
        for download in downloads
        {
            let id = download
                .nexus_mod_id
                .map(|id| format!(" nexus:{id}"))
                .unwrap_or_default();
            println!(
                "{:<20} {:<58} {:>8}{id}",
                download.game_id,
                download.display_name,
                human_bytes(download.bytes)
            );
            println!("  {}", download.file_name);
        }
    }
    return Ok(());
}

fn handle_vortex_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vortex needs status, list or import"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut vortex_game: Option<String> = None;
    let mut include_extensions = false;
    let mut dry_run = false;
    let mut fetch_metadata = true;
    let mut match_text: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--extensions" => include_extensions = true,
            "--dry-run" => dry_run = true,
            "--no-metadata" => fetch_metadata = false,
            "--vortex-game" =>
            {
                vortex_game =
                    Some(iter.next().ok_or_else(|| usage_error("--vortex-game needs an id"))?);
            }
            "--match" =>
            {
                match_text =
                    Some(iter.next().ok_or_else(|| usage_error("--match needs text"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`; vortex takes status, list or import"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" =>
        {
            let status = vortex_status();
            if json
            {
                print_json_report(&status)?;
            }
            else
            {
                println!("Vortex data : {}", status.root);
                println!("downloads   : {}", status.downloads_root);
                println!("present     : {}", status.exists);
                println!("archives    : {}", status.downloads);
                for (game, count) in &status.by_game
                {
                    println!("  {game:<28} {count}");
                }
            }
            Ok(())
        }
        "list" => print_vortex_downloads(
            &game_root,
            OutputMode::from_json(json),
            if include_extensions
            {
                ExtensionScope::Include
            }
            else
            {
                ExtensionScope::GameOnly
            },
            vortex_game,
        ),

        "import" =>
        {
            let report = import_vortex_downloads(
                &game_root,
                &VortexImportOptions {
                    vortex_game,
                    include_extensions,
                    dry_run,
                    fetch_metadata,
                    match_text,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                print_vortex_import(&report, if dry_run { " (dry run)" } else { "" });
            }
            Ok(())
        }
        other =>
        {
            Err(usage_error(&format!(
                "unknown vortex subcommand `{other}`; expected status, list or import"
            )))
        }
    };
}

/// Print a Vortex import report for humans.
fn print_vortex_import(report: &VortexImportReport, suffix: &str)
{
    println!(
        "Vortex import: {} imported, {} skipped, {} failed{suffix}",
        report.imported, report.skipped, report.failed
    );
    for entry in &report.entries
    {
        println!("  [{}] {} — {}", entry.status, entry.game_id, entry.display_name);
        if let Some(error) = entry.error.as_deref()
        {
            println!("    {error}");
        }
    }
}

/// A `mod display backfill` invocation.
struct DisplayBackfillRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    network: bool,
}

/// A `mod display show` invocation.
struct DisplayShowRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    id: Option<String>,
}

/// A `mod display set` invocation.
struct DisplaySetRequest<'a>
{
    game_root: &'a Path,
    json: bool,
    id: Option<String>,
    name: Option<String>,
    author: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    thumbnail: Option<String>,
    clear: bool,
}

fn handle_mod_display_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("mod display needs show, set or backfill"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut network = false;
    let mut clear = false;
    let mut name: Option<String> = None;
    let mut author: Option<String> = None;
    let mut summary: Option<String> = None;
    let mut description: Option<String> = None;
    let mut thumbnail: Option<String> = None;
    let mut id: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--network" => network = true,
            "--clear" => clear = true,
            "--name" =>
            {
                name = Some(iter.next().ok_or_else(|| usage_error("--name needs text"))?);
            }
            "--author" =>
            {
                author = Some(iter.next().ok_or_else(|| usage_error("--author needs text"))?);
            }
            "--summary" =>
            {
                summary = Some(iter.next().ok_or_else(|| usage_error("--summary needs text"))?);
            }
            "--description" =>
            {
                description =
                    Some(iter.next().ok_or_else(|| usage_error("--description needs text"))?);
            }
            "--thumbnail" =>
            {
                thumbnail =
                    Some(iter.next().ok_or_else(|| usage_error("--thumbnail needs a path or URL"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("mod display takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    return match subcommand.as_str()
    {
        "backfill" => backfill_mod_display(DisplayBackfillRequest {
            game_root: &game_root,
            json,
            network,
        }),

        "show" => show_mod_display(DisplayShowRequest {
            game_root: &game_root,
            json,
            id,
        }),

        "set" => set_mod_display(DisplaySetRequest {
            game_root: &game_root,
            json,
            id,
            name,
            author,
            summary,
            description,
            thumbnail,
            clear,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown mod display subcommand `{other}`; expected show, set or backfill"
            )))
        }
    };
}

/// Update every mod's display record from local package/readme metadata,
/// optionally refreshing hosted metadata for confirmed sources.
fn backfill_mod_display(request: DisplayBackfillRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let network = request.network;
    let report = backfill_display_metadata(game_root)?;
    if network
    {
        let _ = refresh_display_metadata(
            game_root,
            None,
            DisplayRefreshOptions {
                network: true,
                require_confirmed: false,
                force: false,
            },
        );
    }
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "display metadata: {} updated, {} pruned, {} error(s)",
            report.updated,
            report.skipped,
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    return Ok(());

}

/// Print one mod's effective display fields.
fn show_mod_display(request: DisplayShowRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let id = id.ok_or_else(|| usage_error("mod display show needs a mod id"))?;
    let state_root = state_directory(game_root);
    let config_path = state_root.join("mods").join(&id).join("mod.json");
    let config = read_mod_config_json(&config_path)?;
    let records = read_display_meta(&state_root);
    let meta = read_mod_meta(&state_root);
    let display =
        effective_display(&state_root, &config, records.get(&id), meta.get(&id));
    if json
    {
        print_json_report(&display)?;
    }
    else
    {
        println!("{}  [{}]", display.title, id);
        if let Some(author) = display.author.as_deref()
        {
            println!("author: {author}");
        }
        if let Some(version) = display.version.as_deref()
        {
            println!("version: {version}");
        }
        if let Some(page) = display.page_url.as_deref()
        {
            println!("page: {page}");
        }
        if let Some(summary) = display.summary.as_deref()
        {
            println!("summary: {summary}");
        }
        if let Some(description) = display.description.as_deref()
        {
            println!();
            println!("{description}");
        }
        if let Some(thumbnail) = display.thumbnail_path.as_deref()
        {
            println!();
            println!("thumbnail: {}", thumbnail.display());
        }
    }
    return Ok(());

}

/// Write manual display overrides for one mod.
fn set_mod_display(request: DisplaySetRequest<'_>) -> Result<(), AppError>
{
    let game_root = request.game_root;
    let json = request.json;
    let id = request.id;
    let name = request.name;
    let author = request.author;
    let summary = request.summary;
    let description = request.description;
    let thumbnail = request.thumbnail;
    let clear = request.clear;
    let id = id.ok_or_else(|| usage_error("mod display set needs a mod id"))?;
    set_mod_display_override(
        game_root,
        &id,
        ModDisplayOverride {
            display_name: name.as_deref(),
            author: author.as_deref(),
            summary: summary.as_deref(),
            description: description.as_deref(),
            thumbnail: thumbnail.as_deref(),
            clear,
        },
    )?;
    if json
    {
        print_json_report(&serde_json::json!({
            "mod": id,
            "updated": true,
            "cleared": clear,
        }))?;
    }
    else
    {
        println!("display metadata updated for {id}");
    }
    return Ok(());

}

fn handle_mod_refresh_metadata_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut ids: Vec<String> = Vec::new();
    let mut all = false;
    let mut no_network = false;
    let mut force = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--no-network" => no_network = true,
            "--force" => force = true,
            "--json" => json = true,
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => ids.push(other.to_string()),
        }
    }
    if !all && ids.is_empty()
    {
        return Err(usage_error(
            "mod refresh-metadata needs a mod id or --all",
        ));
    }
    let report = refresh_display_metadata(
        &game_root,
        if all
        {
            None
        }
        else
        {
            Some(&ids)
        },
        DisplayRefreshOptions {
            network: !no_network,
            require_confirmed: false,
            force,
        },
    )?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!(
            "metadata: {} refreshed, {} skipped, {} error(s)",
            report.refreshed.len(),
            report.skipped.len(),
            report.errors.len()
        );
        for error in report.errors
        {
            println!("  error: {error}");
        }
    }
    return Ok(());
}

fn handle_review_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let state = cursor.required("review state (approved, needs-review, or auto)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let review = match state.to_ascii_lowercase().as_str()
    {
        "approved" | "approve" => "approved".to_string(),
        "needs-review" | "needs_review" | "review" => "needs-review".to_string(),
        "auto" => review_state_for_shape(&game_root, &mod_id),
        other => {
            return Err(usage_error(&format!(
                "unknown review state `{other}`; use approved, needs-review, or auto"
            )));
        }
    };
    let path = set_mod_config_review(&game_root, &mod_id, &review)?;
    println!("review: {review}");
    println!("mod json: {}", path.display());
    return Ok(());
}

/// The review state a fresh import would have written, based on the recorded
/// shape. A shape requiring review restores `needs-review`; anything else is
/// `auto`.
fn review_state_for_shape(game_root: &Path, mod_id: &str) -> String
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return "needs-review".to_string();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return "needs-review".to_string();
    };
    let shape = value
        .get("shape")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    return match shape
    {
        "direct-game-tree" | "img-pack" | "installer-payload" => "needs-review".to_string(),
        _ => "auto".to_string(),
    };
}

fn handle_deps_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut declared = false;
    let mut satisfy = false;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut write_catalog: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--declared" => declared = true,
            "--satisfy" =>
            {
                satisfy = true;
                declared = true;
            }
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile requires a name"))?;
                profile = Some(safe_name(&value));
            }
            "--write-catalog" => {
                write_catalog = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--write-catalog requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(path) = write_catalog
    {
        write_catalog_template(&path)?;
        println!("wrote dependency catalog template: {}", path.display());
        println!("fill in source.url and source.sha256, then set `dependency_catalog` to this path");
    }
    if declared
    {
        let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
        if satisfy
        {
            let report = satisfy_declared_dependencies(&game_root, &profile_name)?;
            return print_satisfy_report(&report, OutputMode::from_json(json));
        }
        let requirements = collect_declared_requirements(&game_root, &profile_name)?;
        return print_declared_requirements(&profile_name, &requirements, OutputMode::from_json(json));
    }
    let statuses = collect_dependency_status(&game_root);
    return print_dependencies(&statuses, OutputMode::from_json(json));
}

const CROSS_KIND_ROWS_SHOWN: usize = 20;

fn print_satisfy_report(report: &DeclaredSatisfyReport, json: OutputMode) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile `{}`: {} declared requirement(s); {} provider(s) enabled, {} missing, {} version-mismatched, {} held back by a declared conflict",
        report.profile,
        report.requirements,
        report.enabled.len(),
        report.missing.len(),
        report.refused.len(),
        report.conflicting.len()
    );
    for enabled in &report.enabled
    {
        println!(
            "  enabled `{}` for {} -> {}",
            enabled.provider, enabled.dependent, enabled.dependency
        );
    }
    for requirement in &report.missing
    {
        print_declared_line(requirement);
    }
    for requirement in &report.refused
    {
        print_declared_line(requirement);
    }
    for requirement in &report.conflicting
    {
        print_declared_line(requirement);
    }
    return Ok(());
}

fn print_declared_requirements(
    profile: &str,
    requirements: &[DeclaredRequirement],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(requirements)
            .map_err(|err| AppError::Tool(format!("serialize declared dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if requirements.is_empty()
    {
        println!("profile `{profile}`: no package-declared dependencies");
        return Ok(());
    }
    println!("declared dependencies for profile `{profile}`:");
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for requirement in requirements
    {
        *counts.entry(requirement.status.as_str()).or_default() += 1;
        print_declared_line(requirement);
    }
    let summary: Vec<String> = counts
        .iter()
        .map(|(status, count)| format!("{count} {status}"))
        .collect();
    println!(
        "{} requirement(s): {}",
        requirements.len(),
        summary.join(", ")
    );
    return Ok(());
}

/// Per-mod wins and losses across the profile's conflicting files, ordered by
/// who loses most, then the winner/loser pairs those losses come from.
fn print_mod_conflict_summary(profile: &str, report: &ModConflictReport)
{
    println!("profile: {profile}");
    if report.mods.is_empty()
    {
        println!("no file conflicts in this profile");
    }
    else
    {
        println!(
            "{} mod(s) share file targets (wins = this mod's copy lands; losses = another mod's copy lands; `conflicts --diff` separates byte-identical copies):",
            report.mods.len()
        );
    }
    for entry in &report.mods
    {
        let undecided = if entry.undecided > 0
        {
            format!(", {} undecided", entry.undecided)
        }
        else
        {
            String::new()
        };
        println!(
            "  {}: wins {}, loses {}{undecided}",
            entry.mod_id, entry.wins, entry.losses
        );
    }
    if !report.shadowed.is_empty()
    {
        println!(
            "{} mod(s) install no copyable file (every target they provide is won by another mod):",
            report.shadowed.len()
        );
        for shadowed in &report.shadowed
        {
            println!(
                "  {}: {} target(s), {} wins {}",
                shadowed.mod_id, shadowed.provided, shadowed.winner, shadowed.won_by_winner
            );
        }
    }
    if !report.pairs.is_empty()
    {
        println!(
            "{} mod-vs-mod pair(s) set which copy lands (swap the pair to flip the landing; `--diff` shows which copies actually differ):",
            report.pairs.len()
        );
        for pair in &report.pairs
        {
            println!(
                "  {} lands over {} for {} shared file(s)",
                pair.winner, pair.loser, pair.files
            );
        }
    }
    if report.steps.shared > 0
    {
        println!(
            "{} shared external-tool target(s): {} decided, {} undecided (apply one per target; `step-suggest --apply` records the load-order default):",
            report.steps.shared, report.steps.decided, report.steps.undecided
        );
        for provider in &report.steps.suggested_providers
        {
            println!(
                "  {} would be applied for {} undecided target(s)",
                provider.mod_id, provider.targets
            );
        }
    }
    if !report.cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            report.cross_kind.len()
        );
        for collision in report.cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if report.cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                report.cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !report.bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider):",
            report.bootstrap.len()
        );
        for collision in report.bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
}

fn handle_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut confirmed = false;
    let mut allow_unverified = false;
    let mut url: Option<String> = None;
    let mut sha256: Option<String> = None;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => confirmed = true,
            "--allow-unverified" => allow_unverified = true,
            "--url" => {
                url = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--url requires an https URL"))?,
                );
            }
            "--sha256" => {
                sha256 = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--sha256 requires a hex digest"))?,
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
                if id.is_some()
                {
                    return Err(usage_error("fetch takes exactly one dependency id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("fetch needs a dependency id; run `deps` to list ids"))?;
    let path = fetch_dependency(&game_root, &id, DependencyFetch {
        confirmed,
        allow_unverified,
        url_override: url.as_deref(),
        sha_override: sha256.as_deref(),
    })?;
    println!("downloaded: {}", path.display());
    return Ok(());
}

pub(crate) fn print_dependencies(
    statuses: &[DependencyStatus],
    json: OutputMode,
) -> Result<(), AppError>
{
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(statuses)
            .map_err(|err| AppError::Tool(format!("serialize dependencies: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if statuses.is_empty()
    {
        println!("no dependencies to check: the built-in catalog covers GTA San Andreas; list this game's in a dependency catalog (`deps --write-catalog <path>`)");
    }
    for status in statuses
    {
        let state = if status.found { "present" } else { "missing" };
        let optional = if status.optional { " optional" } else { "" };
        println!("{:<22} {:<8}{}  {}", status.id, state, optional, status.name);
        if !status.evidence.is_empty()
        {
            println!("  found: {}", status.evidence.join(", "));
        }
        if !status.required_by.is_empty()
        {
            println!("  required by: {}", status.required_by.join(", "));
        }
        if !status.has_source
        {
            println!("  no fetch source configured (add one in the dependency catalog)");
        }
        if !status.notes.is_empty()
        {
            println!("  note: {}", status.notes);
        }
    }
    return Ok(());
}

fn print_declared_line(requirement: &DeclaredRequirement)
{
    let version = requirement
        .version
        .as_deref()
        .map(|version| format!(" {version}"))
        .unwrap_or_default();
    let provider = requirement
        .provider
        .as_deref()
        .map(|provider| {
            format!(
                "; provider `{provider}`{}",
                if requirement.provider_enabled {
                    ""
                } else {
                    " (disabled)"
                }
            )
        })
        .unwrap_or_default();
    println!(
        "  [{}] {} {} `{}{}`{} ({})",
        requirement.status,
        requirement.dependent,
        requirement.kind,
        requirement.dependency,
        version,
        provider,
        requirement.evidence
    );
}

fn handle_games_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut register = false;
    let mut forget: Option<String> = None;
    let mut roots = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--register" => register = true,
            "--forget" => {
                forget = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--forget requires an instance id"))?,
                );
            }
            "--roots" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--roots requires a path-separated list"));
                };
                roots.extend(env::split_paths(&value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(id) = forget
    {
        if unregister_instance(&id)?
        {
            println!("forgot registered instance {id}");
        }
        else
        {
            println!("no registered instance {id}");
        }
        return Ok(());
    }
    if roots.is_empty()
    {
        roots = discovery_roots(&default_game_root_path(), &load_instances());
    }
    let installs = discover_installs(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize game installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if installs.is_empty()
    {
        println!("No supported game installs found. Pass --roots <steam common folder>.");
        return Ok(());
    }
    if register
    {
        match register_installs(&installs)?
        {
            Some(path) => println!("registered {} installs in {}", installs.len(), path.display()),
            None => println!("could not determine a registry location; set a config path"),
        }
    }
    for install in installs
    {
        println!(
            "{} [{}] {}",
            install.display_name,
            install.adapter.as_str(),
            install.root
        );
        println!("  instance id: {}", install.id);
        for variant in &install.variants
        {
            println!(
                "  {} ({}): {}",
                variant.display_name,
                variant.id,
                variant.executables.join(", ")
            );
            if !variant.episodes.is_empty()
            {
                println!("    episodes: {}", variant.episodes.join(", "));
            }
            println!(
                "    strategies: placement={} deployment={} load-order={} conflict={} launch={} saves={} bootstrap={}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            );
        }
    }
    return Ok(());
}

fn handle_bootstrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut learn = false;
    let mut game_root = None;
    let mut subcommand = "verify".to_string();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--learn" => learn = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => subcommand = other.to_string(),
        }
    }
    if subcommand != "verify"
    {
        return Err(AppError::Usage(format!(
            "unknown bootstrap subcommand `{subcommand}`; expected verify"
        )));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let report = collect_bootstrap_report(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap report: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("bootstrap: {}", report.game_root);
        for check in &report.checks
        {
            let status = if check.ok { "ok" } else if check.required { "MISSING" } else { "warn" };
            println!("[{status}] {}: {}", check.label, check.detail);
            if !check.ok
            {
                println!("  path: {}", check.path);
            }
        }
        println!(
            "summary: {} required error(s), {} optional warning(s)",
            report.errors, report.warnings
        );
    }
    if learn
    {
        let path = learn_bootstrap_baseline(&game_root)?;
        println!("baseline: {}", path.display());
    }
    if report.errors > 0
    {
        std::process::exit(1);
    }
    return Ok(());
}

fn handle_adopt_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut activate = false;
    let mut merge = false;
    let mut profile_name: Option<String> = None;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--activate" => activate = true,
            "--merge" => merge = true,
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile_name = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if apply
    {
        let name = profile_name.unwrap_or_else(|| {
            format!("adopted-{}", human_datetime(unix_now()).replace([':', ' '], "-"))
        });
        let _lock = acquire_run_lock(&game_root)?;
        let result = apply_adopt(
            &game_root,
            &name,
            if activate
            {
                Activation::Activate
            }
            else
            {
                Activation::LeaveInactive
            },
            if merge
            {
                ProfileMerge::Merge
            }
            else
            {
                ProfileMerge::RefuseExisting
            },
        )?;
        println!("adopted profile: {}", result.profile);
        println!(
            "matched: {}, local packages: {}, bootstrap skipped: {}, direct changes skipped: {}",
            result.matched,
            result.local,
            result.skipped_bootstrap,
            result.skipped_direct
        );
        if result.skipped_existing > 0
        {
            println!("already in profile: {}", result.skipped_existing);
        }
        if result.identity_roots > 0
        {
            println!(
                "identity roots for matched live folders: {}",
                result.identity_roots
            );
        }
        if activate
        {
            println!("active profile: {}", result.profile);
        }
        return Ok(());
    }
    let report = collect_adopt_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize adopt report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("adopt: {}", report.game_root);
    println!("profile: {}", report.profile);
    println!("candidate folders: {}", report.candidates.len());
    for candidate in &report.candidates
    {
        let matched = candidate
            .matched_mod
            .as_deref()
            .unwrap_or("unmatched");
        println!(
            "  {} -> {matched} ({:.0}%) {} files / {} bytes",
            candidate.folder,
            candidate.confidence * PERCENT,
            candidate.files,
            candidate.bytes
        );
        for evidence in &candidate.evidence
        {
            println!("    {evidence}");
        }
    }
    println!("bootstrap:");
    for item in &report.bootstrap
    {
        println!("  {item}");
    }
    println!("root ASIs (unmanaged): {}", report.root_asis.len());
    for item in &report.root_asis
    {
        println!("  {item}");
    }
    println!("CLEO files: {}", report.cleo_files);
    println!("direct candidates: {}", report.direct_changes.len());
    for change in &report.direct_changes
    {
        println!("  {} ({} bytes, mtime={})", change.path, change.bytes, change.mtime_unix);
    }
    for warning in &report.warnings
    {
        println!("warning: {warning}");
    }
    return Ok(());
}

fn handle_save_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves inspect takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves inspect needs a save file"))?;
    let info = inspect_save_file(&path)?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("save: {}", info.file);
    if let Some(slot) = info.slot
    {
        println!("slot: {slot}");
    }
    if let Some(name) = &info.save_name
    {
        if !name.is_empty()
        {
            println!("name: {name}");
        }
    }
    println!(
        "size: {} byte(s), checksum: {}",
        info.bytes,
        if info.checksum_ok { "ok" } else { "mismatch" }
    );
    println!("version: {:#010x}", info.version);
    if let Some(money) = info.money
    {
        println!("money: ${money}");
    }
    if let Some(missions) = info.mission_count
    {
        println!("missions: {missions}");
    }
    if let Some(address) = info.on_mission_address
    {
        println!("on-mission variable address: {address:#010x}");
    }
    for note in &info.confidence
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_save_dump_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut block: Option<usize> = None;
    let mut json = false;
    let mut hex = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--hex" => hex = true,
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves dump --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves dump --block requires a number: {err}"))
                })?;
                block = Some(number);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves dump takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves dump needs a save file"))?;
    if let Some(number) = block
    {
        let save = read_save(&path)?;
        let Some(entry) = save.blocks.get(number) else {
            return Err(usage_error(&format!(
                "the save has no block {number}; the table has {} blocks",
                save.blocks.len()
            )));
        };
        if json
        {
            print_json_report(entry)?;
            return Ok(());
        }
        println!(
            "block {} {}: payload {:#x}, {} byte(s)",
            entry.number, entry.name, entry.payload_offset, entry.length
        );
        if hex
        {
            let payload = save.payload(number);
            for (row, chunk) in payload.chunks(32).enumerate()
            {
                let offset = row.saturating_mul(32);
                let cells: Vec<String> = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
                println!("  {offset:06x}  {}", cells.join(" "));
            }
        }
        return Ok(());
    }
    let dump = dump_save(&path)?;
    if json
    {
        print_json_report(&dump)?;
        return Ok(());
    }
    println!("save: {}", path.display());
    println!(
        "size: {} byte(s), checksum: {}",
        dump.size,
        if dump.checksum_ok { "ok" } else { "mismatch" }
    );
    if let Some(header) = &dump.header
    {
        println!(
            "version: {:#010x} ({}), name: {}",
            header.version, header.version_bytes, header.save_name
        );
        println!(
            "clock: month {} day {} {:02}:{:02}, weather {}",
            header.month, header.day, header.hour, header.minute, header.weather
        );
    }
    if let Some(info) = &dump.player_info
    {
        println!("money: ${}", info.money);
    }
    if let Some(script) = &dump.script
    {
        println!(
            "script: {} mission(s), {} thread(s), {} global(s)",
            script.mission_count, script.thread_count, script.global_count
        );
    }
    if let Some(stats) = &dump.stats
    {
        println!(
            "stats: {} float, {} int, last mission {}",
            stats.float_stats.len(),
            stats.int_stats.len(),
            stats.last_mission
        );
    }
    if let Some(tags) = &dump.tags
    {
        println!(
            "tags: {} total, {} fully painted, {} unpainted",
            tags.count, tags.fully_painted, tags.unpainted
        );
    }
    if let Some(jumps) = &dump.stunt_jumps
    {
        println!(
            "stunt jumps: {}/{} completed, {} found",
            jumps.completed.len(),
            jumps.count,
            jumps.found.len()
        );
    }
    println!("blocks:");
    for entry in &dump.blocks
    {
        println!(
            "  {:2} {:<24} payload {:#07x} length {:#06x}{}",
            entry.number,
            entry.name,
            entry.payload_offset,
            entry.length,
            if entry.gap_after.is_empty() { String::new() } else { format!(" ({} gap byte(s))", entry.gap_after.len()) }
        );
    }
    for note in &dump.notes
    {
        println!("  note: {note}");
    }
    return Ok(());
}

fn handle_save_get_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut address: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if address.is_none()
                {
                    address = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("saves get takes one file and one address"));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves get needs a save file"))?;
    let address = address.ok_or_else(|| usage_error("saves get needs an address"))?;
    let save = read_save(&path)?;
    let field = resolve(&save, &address)?;
    let value = field.read(&save.bytes).ok_or_else(|| {
        AppError::Usage(format!("address `{address}` has no readable value"))
    })?;
    if json
    {
        print_json_report(&serde_json::json!({
            "address": address,
            "value": value,
        }))?;
        return Ok(());
    }
    println!("{value}");
    return Ok(());
}

fn handle_save_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut edits: Vec<(String, String)> = Vec::new();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            "--set" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --set requires address=value"));
                };
                let Some((address, new_value)) = value.split_once('=') else {
                    return Err(usage_error(&format!(
                        "saves patch --set needs address=value, got `{value}`"
                    )));
                };
                edits.push((address.to_string(), new_value.to_string()));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves patch takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves patch needs a save file"))?;
    let report = edit_save(&path, output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

fn handle_save_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut left: Option<PathBuf> = None;
    let mut right: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if left.is_none()
                {
                    left = Some(PathBuf::from(other));
                }
                else if right.is_none()
                {
                    right = Some(PathBuf::from(other));
                }
                else
                {
                    return Err(usage_error("saves diff takes two save files"));
                }
            }
        }
    }
    let left = left.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let right = right.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let left_save = read_save(&left)?;
    let right_save = read_save(&right)?;
    let mut values: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for entry in enumerate(&left_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .0 = Some(entry.value);
    }
    for entry in enumerate(&right_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .1 = Some(entry.value);
    }
    let rows: Vec<serde_json::Value> = values
        .into_iter()
        .filter(|(_, (a, b))| a != b)
        .map(|(address, (a, b))| {
            serde_json::json!({
                "address": address,
                "left": a,
                "right": b,
            })
        })
        .collect();
    if json
    {
        print_json_report(&serde_json::json!({ "differences": rows }))?;
        return Ok(());
    }
    if rows.is_empty()
    {
        println!("the two saves match on every named field");
    }
    for row in &rows
    {
        println!(
            "{}: {} -> {}",
            row["address"].as_str().unwrap_or("?"),
            row["left"].as_str().unwrap_or("(absent)"),
            row["right"].as_str().unwrap_or("(absent)")
        );
    }
    return Ok(());
}

fn handle_save_edit_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut money: Option<i64> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--name" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --name requires a value"));
                };
                name = Some(value);
            }
            "--money" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --money requires a value"));
                };
                money = Some(value.parse::<i64>().map_err(|err| {
                    usage_error(&format!("saves edit --money requires an integer: {err}"))
                })?);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves edit takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves edit needs a save file"))?;
    let output = output.ok_or_else(|| {
        usage_error(
            "saves edit needs --output <new-file>; the original save is never modified",
        )
    })?;
    if name.is_none() && money.is_none()
    {
        return Err(usage_error("saves edit needs --name and/or --money"));
    }
    let mut document = open_save_document(&path)?;
    if let Some(name) = name.as_deref()
    {
        document.set_name(name)?;
    }
    if let Some(money) = money
    {
        document.set_money(money)?;
    }
    let report = document.write_derived(&output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("derived: {} ({})", report.output, report.output_sha256);
    for change in &report.changes
    {
        println!("  {change}");
    }
    return Ok(());
}

fn handle_save_replay_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut check: Option<String> = None;
    let mut json = false;
    let mut simulate = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--simulate" => simulate = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            "--check" =>
            {
                check = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--check needs a digest"))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves replay takes one trace path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves replay needs a trace path"))?;
    let trace = read_replay_trace(&path)?;
    if let Some(expected) = check.as_deref()
    {
        let normalize = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if normalize(expected) != normalize(&trace.digest)
        {
            return Err(AppError::Tool(format!(
                "replay digest mismatch: expected {expected}, found {}",
                trace.digest
            )));
        }
    }
    if let Some(output) = output.as_deref()
    {
        write_replay_jsonl(&trace, output)?;
    }
    let simulated = if simulate
    {
        Some(simulate_replay(&trace)?)
    }
    else
    {
        None
    };
    let report = replay_report(&trace, output.as_deref(), simulated);
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("trace   : {}", report.path);
        println!("profile : {}", report.profile);
        println!("events  : {}", report.events);
        println!("arrivals: {}", report.arrivals);
        println!("sticks  : {}", report.sticks);
        println!("triggers: {}", report.triggers);
        println!("pointers: {}", report.pointers);
        println!("clicks  : {}", report.clicks);
        println!("duration: {} ms", report.duration_millis);
        println!("digest  : {}", report.digest);
        if let Some(output) = report.output.as_deref()
        {
            println!("stream  : {output}");
        }
        if let Some(state) = report.simulated.as_ref()
        {
            let held = if state.held.is_empty()
            {
                "-".to_string()
            }
            else
            {
                state.held.iter().cloned().collect::<Vec<_>>().join(", ")
            };
            println!("held    : {held}");
            println!(
                "inputs  : {} sticks, {} triggers, {} clicks, {} unresolved arrivals",
                state.sticks.len(),
                state.triggers.len(),
                state.clicks,
                state.unresolved_arrivals
            );
        }
    }
    return Ok(());
}

fn handle_save_artifact_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves artifact needs inspect"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown saves artifact subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut path: Option<PathBuf> = None;
    let mut provider = "input-lab".to_string();
    let mut format: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--provider" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--provider requires a kind"));
                };
                provider = value;
            }
            "--format" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--format requires a name"));
                };
                format = Some(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error(
                        "saves artifact inspect takes one artifact path",
                    ));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| {
        usage_error("saves artifact inspect needs an artifact path")
    })?;
    let inspection = inspect_artifact(&provider, format.as_deref(), &path)?;
    if json
    {
        print_json_report(&inspection)?;
        return Ok(());
    }
    println!("artifact: {}", inspection.path);
    println!(
        "provider: {}; format: {}; kind: {}; valid: {}",
        inspection.provider,
        inspection.format.as_deref().unwrap_or("unspecified"),
        inspection.kind,
        inspection.valid
    );
    if let Some(trace) = &inspection.trace
    {
        println!(
            "trace: profile {}; {} arrival(s), {} stick(s), {} trigger(s), {} pointer(s), {} click(s){}",
            trace.profile,
            trace.arrivals,
            trace.sticks,
            trace.triggers,
            trace.pointers,
            trace.clicks,
            trace
                .duration_millis
                .map(|millis| format!(", {millis} ms span"))
                .unwrap_or_default()
        );
    }
    if let Some(state) = &inspection.emulator
    {
        println!(
            "state: {} byte(s){}{}{}",
            state.bytes,
            state
                .container
                .as_deref()
                .map(|container| format!(", {container} container"))
                .unwrap_or_default(),
            state
                .core
                .as_deref()
                .map(|core| format!(", core {core}"))
                .unwrap_or_default(),
            state
                .entries
                .map(|entries| format!(", {entries} entry/entries"))
                .unwrap_or_default()
        );
        if let Some(marker) = &state.version_marker
        {
            println!("  version marker: {marker}");
        }
        if let Some(version) = &state.state_version
        {
            println!("  state version: {version}");
        }
        if let Some(layout) = &state.layout_sha256
        {
            println!("  layout: {layout}");
        }
        for memory in &state.memory_entries
        {
            println!("  memory: {} ({} bytes)", memory.name, memory.bytes);
        }
        if let Some(context) = &inspection.emulator_context
        {
            println!(
                "  context: core {}{}, system {}, determinism {}",
                context.core_id,
                context
                    .core_version
                    .as_deref()
                    .map(|version| format!(" {version}"))
                    .unwrap_or_default(),
                context.system.as_deref().unwrap_or("unknown"),
                context.determinism.as_deref().unwrap_or("unknown")
            );
            if let Some(image) = &context.image_sha256
            {
                println!("    image: {image}");
            }
            if let Some(config) = &context.config_sha256
            {
                println!("    config: {config}");
            }
        }
    }
    for note in &inspection.notes
    {
        println!("  {note}");
    }
    if !inspection.valid
    {
        return Err(AppError::Usage(format!(
            "artifact {} failed format validation",
            path.display()
        )));
    }
    return Ok(());
}

fn handle_save_runtime_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().ok_or_else(|| {
        usage_error("saves runtime needs status, request or ingest")
    })?;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut reason = "runtime bridge capture".to_string();
    let mut make_active = false;
    let mut json = false;
    let mut positional = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--active" => make_active = true,
            "--reason" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--reason requires text"));
                };
                reason = value;
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    return match subcommand.as_str()
    {
        "status" => save_runtime_status(&game_root, OutputMode::from_json(json), &profile, &positional),

        "request" => save_runtime_request(SaveRuntimeRequestOptions {
            game_root: &game_root,
            json,
            profile: &profile,
            reason: &reason,
            make_active,
            positional: &positional,
        }),

        "ingest" => save_runtime_ingest(&game_root, OutputMode::from_json(json), &positional),

        other =>
        {
            Err(usage_error(&format!(
                "unknown saves runtime subcommand `{other}`; expected status, request or ingest"
            )))
        }
    };
}

/// Ask the running game's bridge to capture its runtime state.
struct SaveRuntimeRequestOptions<'a>
{
    game_root: &'a Path,
    json: bool,
    profile: &'a str,
    reason: &'a str,
    make_active: bool,
    positional: &'a [String],
}

/// Report the runtime bridge's handshake state.
fn save_runtime_status(game_root: &Path, json: OutputMode, profile: &str, positional: &[String]) -> Result<(), AppError>
{
    if !positional.is_empty()
    {
        return Err(usage_error("saves runtime status takes no positional argument"));
    }
    let status = runtime_bridge_status(game_root, Some(profile));
    if json.is_json()
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("bridge: {}", status.path);
    println!(
        "present: {}; valid: {}; alive: {}; stale: {}; active: {}",
        status.present, status.valid, status.alive, status.stale, status.active
    );
    if let Some(adapter) = &status.adapter
    {
        println!(
            "adapter: {adapter}; pid: {}; heartbeat age: {}",
            status.pid.map(|pid| pid.to_string()).unwrap_or_else(|| "?".to_string()),
            status
                .heartbeat_age_secs
                .map(|age| format!("{age}s"))
                .unwrap_or_else(|| "?".to_string())
        );
    }
    if !status.capabilities.is_empty()
    {
        println!("capabilities: {}", status.capabilities.join(", "));
    }
    for note in &status.notes
    {
        println!("  {note}");
    }
    return Ok(());

}

fn save_runtime_request(options: SaveRuntimeRequestOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let profile = options.profile;
    let reason = options.reason;
    let make_active = options.make_active;
    let positional = options.positional;
    if positional.len() != 1
    {
        return Err(usage_error(
            "saves runtime request needs one save-set name",
        ));
    }
    let report = request_runtime_capture(RuntimeCaptureSpec {
        game_root,
        profile,
        save_set: &positional[0],
        reason,
        make_active,
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("runtime capture request: {}", report.request.id);
    println!("request file: {}", report.path);
    println!("staging directory: {}", report.request.artifact_root);
    println!(
        "the bridge must write its response to the runtime responses directory"
    );
    return Ok(());

}

/// Ingest the bridge's response as a save-set revision.
fn save_runtime_ingest(game_root: &Path, json: OutputMode, positional: &[String]) -> Result<(), AppError>
{
    if positional.len() != 1
    {
        return Err(usage_error("saves runtime ingest needs one request id"));
    }
    let report = ingest_runtime_response(game_root, &positional[0])?;
    if json.is_json()
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "ingested runtime capture {} as revision {}{}",
        report.request_id,
        report.revision,
        if report.made_active { " (active)" } else { "" }
    );
    println!(
        "artifact: {} ({}); format: {}",
        report.artifact_root,
        report.sha256,
        report.format.as_deref().unwrap_or("unspecified")
    );
    return Ok(());

}

/// Restore a snapshot after the confirmation and lock, then report the result.
struct SaveRestoreCommandOptions<'a>
{
    game_root: &'a Path,
    policy: &'a ResolvedSavePolicy,
    positional: &'a [String],
    yes: bool,
    force: bool,
}

fn handle_saves_command(arguments: Vec<String>) -> Result<(), AppError>
{
    // Save sets and managed sessions have their own flag grammar; dispatch them
    // before the legacy save-policy parser so new flags are not rejected.
    if let Some(first) = arguments.first()
    {
        if first == "inspect"
        {
            return handle_save_inspect_command(arguments.into_iter().skip(1).collect());
        }
        if first == "dump"
        {
            return handle_save_dump_command(arguments.into_iter().skip(1).collect());
        }
        if first == "get"
        {
            return handle_save_get_command(arguments.into_iter().skip(1).collect());
        }
        if first == "patch"
        {
            return handle_save_patch_command(arguments.into_iter().skip(1).collect());
        }
        if first == "diff"
        {
            return handle_save_diff_command(arguments.into_iter().skip(1).collect());
        }
        if first == "copy"
        {
            return handle_save_copy_command(arguments.into_iter().skip(1).collect());
        }
        if first == "preset"
        {
            return handle_save_preset_command(arguments.into_iter().skip(1).collect());
        }
        if first == "edit"
        {
            return handle_save_edit_command(arguments.into_iter().skip(1).collect());
        }
        if first == "artifact"
        {
            return handle_save_artifact_command(arguments.into_iter().skip(1).collect());
        }
        if first == "runtime"
        {
            return handle_save_runtime_command(arguments.into_iter().skip(1).collect());
        }
        if first == "replay"
        {
            return handle_save_replay_command(arguments.into_iter().skip(1).collect());
        }
        if first == "set"
        {
            return handle_save_set_command(arguments.into_iter().skip(1).collect());
        }
        if first == "session"
        {
            return handle_save_session_command(arguments.into_iter().skip(1).collect());
        }
    }
    let mut subcommand = "history".to_string();
    let mut game_root = None;
    let mut profile = None;
    let mut overrides = SavePolicyOverrides::default();
    let mut positional = Vec::new();
    let mut force = false;
    let mut yes = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--force" => force = true,
            "--yes" => yes = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                overrides.save_root = Some(PathBuf::from(value));
            }
            "--save-backup" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup requires off|snapshot|prompt"));
                };
                overrides.mode = Some(SaveBackupMode::from_name(&value).ok_or_else(|| {
                    usage_error("--save-backup requires off|snapshot|prompt")
                })?);
            }
            "--save-backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-backup-dir requires a path"));
                };
                overrides.backup_dir = Some(PathBuf::from(value));
            }
            "--save-retention" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-retention requires a count"));
                };
                overrides.retention = Some(value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("--save-retention requires a positive integer: {err}"))
                })?);
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    if let Some(first) = positional.first()
    {
        subcommand = first.clone();
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let policy = resolve_save_policy(&game_root, &profile, &overrides);
    return match subcommand.as_str()
    {
        "discover" => return print_saves_discovery(&policy),
        "snapshot" => {
            let snapshot = snapshot_saves(&game_root, &profile, &policy, "manual")?;
            match snapshot
            {
                Some(snapshot) => println!("snapshot: {}", snapshot.directory),
                None => println!("snapshot: none (disabled or no save files)"),
            }
            return Ok(());
        }
        "history" => return print_saves_history(&game_root),
        "record" => {
            let recorded = record_current_saves(&game_root, &profile, &policy)?;
            println!("recorded {recorded} save(s) for profile {profile}");
            return Ok(());
        }
        "restore" => restore_saves_command(SaveRestoreCommandOptions {
            game_root: &game_root,
            policy: &policy,
            positional: &positional,
            yes,
            force,
        }),

        "prune" => {
            prune_save_snapshots(&policy, &profile)?;
            println!("pruned profile {profile}: {}", policy.backup_dir.display());
            return Ok(());
        }
        "policy" => print_saves_policy(&profile, &policy),

        other => {
            return Err(AppError::Usage(format!(
                "unknown saves subcommand `{other}`; expected discover, snapshot, history, record, restore, prune, or policy"
            )));
        }
    };
}

fn restore_saves_command(options: SaveRestoreCommandOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let policy = options.policy;
    let positional = options.positional;
    let yes = options.yes;
    let force = options.force;
    let selector = positional.get(1).ok_or_else(|| {
        usage_error("saves restore needs a snapshot id or directory")
    })?;
    if !yes
    {
        return Err(usage_error(
            "saves restore overwrites live saves; re-run with --yes (and --force if newer)",
        ));
    }
    let _lock = acquire_run_lock(game_root)?;
    let result = restore_save_snapshot(game_root, policy, selector, ForceMode::from_force(force))?;
    println!("restored snapshot: {}", result.snapshot);
    println!("files restored   : {}", result.restored);
    if let Some(safety) = &result.safety_snapshot
    {
        println!("pre-restore copy : {safety}");
    }
    return Ok(());
}

/// Print the resolved save policy for the active profile.
fn print_saves_policy(profile: &str, policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    println!("profile: {profile}");
    println!("mode: {}", policy.mode.label());
    println!(
        "save root: {}",
        policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "(not found)".to_string())
    );
    println!("backup dir: {}", policy.backup_dir.display());
    println!("retention: {}", policy.retention);
    return Ok(());
}

/// Resolve the live save roots for a profile or an explicit root. Save sets are
/// single-root for now, but the manifest format already carries a root list.
type ResolvedSaveRoots = (Vec<(String, PathBuf)>, Option<String>, String);

/// One `saves set providers` invocation.
fn save_set_providers(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let json = options.json;

            let providers = capture_provider_descriptors();
            if json
            {
                print_json_report(&providers)?;
                return Ok(());
            }
            for provider in providers
            {
                let mut capabilities = Vec::new();
                if provider.file_state
                {
                    capabilities.push("file state");
                }
                if provider.transient_state
                {
                    capabilities.push("transient state");
                }
                if provider.machine_state
                {
                    capabilities.push("machine state");
                }
                if provider.restore
                {
                    capabilities.push("restorable");
                }
                println!(
                    "{:<10} {} [{}] — {}",
                    provider.kind,
                    provider.display,
                    capabilities.join(", "),
                    provider.notes
                );
            }
            return Ok(());

}

/// One `saves set list` invocation.
fn save_set_list(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _description = options.description;
    let _revision = options.revision;
    let game_root = options.game_root;
    let json = options.json;

            let sets = list_save_sets(&game_root)?;
            if json
            {
                print_json_report(&sets)?;
                return Ok(());
            }
            if sets.is_empty()
            {
                println!("(no save sets)");
            }
            for set in sets
            {
                println!(
                    "{}: {} revision(s), active {}{}",
                    set.name,
                    set.revisions,
                    set.active.as_deref().unwrap_or("(none)"),
                    set.description
                        .as_deref()
                        .map(|description| format!(" — {description}"))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}

/// The parsed options one save-set subcommand runs on.
struct SaveSetCommandOptions
{
    profile: Option<String>,
    save_roots: Vec<PathBuf>,
    description: Option<String>,
    label_text: Option<String>,
    tags: Vec<String>,
    capture_provider: Option<String>,
    capture_format: Option<String>,
    artifact_path: Option<PathBuf>,
    from_set: Option<String>,
    revision: Option<String>,
    positional: Vec<String>,
    game_root: PathBuf,
    json: bool,
    reason: String,
    from_live: bool,
    empty: bool,
    clear: bool,
    dry_run: bool,
}

/// One `saves set create` invocation.
fn save_set_create(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let description = options.description;
    let from_set = options.from_set;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let from_live = options.from_live;
    let empty = options.empty;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set create needs a name"))?;
            if positional.len() > 1
            {
                return Err(usage_error("saves set create takes one name"));
            }
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if from_live && (from_set.is_some() || empty)
            {
                return Err(usage_error(
                    "--from-live cannot be combined with --from-set or --empty",
                ));
            }
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let source = if let Some(set) = from_set.as_deref()
            {
                NewSaveSetSource::FromSet {
                    set,
                    revision: options.revision.clone(),
                }
            }
            else if empty
            {
                NewSaveSetSource::Empty(&sources)
            }
            else
            {
                NewSaveSetSource::Live(&sources)
            };
            let created =
                create_save_set(&game_root, name, description.as_deref(), source)?;
            if json
            {
                print_json_report(&created)?;
                return Ok(());
            }
            println!(
                "created save set {} ({} revision(s))",
                created.name, created.revisions
            );
            return Ok(());

}

fn save_roots_for_command(
    game_root: &Path,
    profile: Option<&str>,
    save_roots: &[PathBuf],
) -> Result<ResolvedSaveRoots, AppError>
{
    let profile_name = profile
        .map(safe_name)
        .unwrap_or_else(|| read_active_profile(game_root));
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
    if !save_roots.is_empty()
    {
        // Roots are positional; labels are stable and only used for evidence.
        let roots = save_roots
            .iter()
            .enumerate()
            .map(|(index, path)| {
                (
                    if index == 0
                    {
                        "saves".to_string()
                    }
                    else
                    {
                        format!("saves-{}", index + 1)
                    },
                    path.clone(),
                )
            })
            .collect();
        return Ok((roots, adapter, profile_name));
    }
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
        .ok_or_else(|| {
            usage_error(
                "no save root resolved; pass --save-root or configure the save policy",
            )
        })?;
    return Ok((vec![("saves".to_string(), root)], adapter, profile_name));
}

fn save_root_sources(roots: &[(String, PathBuf)]) -> Vec<SaveRootSource<'_>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}

/// One `saves set link` invocation.
fn save_set_link(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set link needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --artifact <path>")
            })?;
            let artifact = link_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactLink {
                    provider,
                    format: capture_format.as_deref(),
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&artifact)?;
                return Ok(());
            }
            println!(
                "linked {} artifact {} ({}) to revision {}",
                artifact.provider,
                artifact.path,
                artifact.sha256,
                positional[1]
            );
            return Ok(());

}

/// One `saves set unlink` invocation.
fn save_set_unlink(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set unlink needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --artifact <path>")
            })?;
            unlink_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactKey {
                    provider,
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&serde_json::json!({
                    "unlinked": true,
                    "revision": positional[1],
                    "provider": provider,
                }))?;
                return Ok(());
            }
            println!(
                "unlinked {provider} artifact {} from revision {}",
                artifact_path.display(),
                positional[1]
            );
            return Ok(());

}

/// One `saves set diff` invocation.
fn save_set_diff(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() < TWO_ARGUMENTS || positional.len() > THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set diff needs <set> <revision> [revision]",
                ));
            }
            let name = &positional[0];
            let from = &positional[1];
            let to = if let Some(to) = positional.get(THIRD_ARGUMENT_INDEX)
            {
                to.clone()
            }
            else
            {
                read_save_set_index(&game_root, name)?
                    .active
                    .ok_or_else(|| usage_error("the set has no active revision to compare with"))?
            };
            let diff = diff_save_revisions(&game_root, name, from, &to)?;
            if json
            {
                print_json_report(&diff)?;
                return Ok(());
            }
            println!("diff {}: {} -> {}", diff.save_set, diff.from, diff.to);
            if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
            {
                let field = |label: &str, left: String, right: String| {
                    if left != right
                    {
                        println!("  {label}: {left} -> {right}");
                    }
                };
                field(
                    "money",
                    before
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                );
                field(
                    "missions",
                    before
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                );
            }
            for root in &diff.roots
            {
                println!(
                    "  root {}: +{} -{} ~{} ={}",
                    root.label,
                    root.added.len(),
                    root.removed.len(),
                    root.changed.len(),
                    root.unchanged
                );
                for file in &root.added
                {
                    println!("    + {}", file.path);
                }
                for file in &root.removed
                {
                    println!("    - {}", file.path);
                }
                for change in &root.changed
                {
                    println!(
                        "    ~ {} ({} -> {} bytes)",
                        change.path, change.from_bytes, change.to_bytes
                    );
                }
            }
            return Ok(());

}

/// One `saves set import` invocation.
fn save_set_import(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set import needs <set> <snapshot-directory>",
                ));
            }
            let source = std::path::PathBuf::from(&positional[1]);
            let imported = import_save_revision(ImportSaveRevision {
                game_root: &game_root,
                save_set: &positional[0],
                source_root: &source,
                reason: &reason,
                source_label: "import",
                label: label_text.as_deref(),
                tags: &tags,
                provider: capture_provider.as_deref(),
                format: capture_format.as_deref(),
                make_active: !clear,
            })?;
            if json
            {
                print_json_report(&imported)?;
                return Ok(());
            }
            println!(
                "imported {} into {} ({} file(s)){}{}",
                imported.id,
                positional[0],
                imported.file_count,
                imported
                    .label
                    .as_deref()
                    .map(|label| format!(" — {label}"))
                    .unwrap_or_default(),
                if imported.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", imported.tags.join(", "))
                }
            );
            return Ok(());

}

/// One `saves set gc` invocation.
fn save_set_gc(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let dry_run = options.dry_run;

            if !positional.is_empty()
            {
                return Err(usage_error("saves set gc takes no arguments"));
            }
            let report = prune_save_objects(&game_root, DryRun::from_dry_run(dry_run))?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "save objects: {} total, {} byte(s) unreferenced, {} removed; orphan revision \
                 directories removed: {}{}",
                report.objects,
                report.bytes,
                report.removed,
                report.orphan_revisions,
                if report.dry_run { " (dry run)" } else { "" }
            );
            return Ok(());

}

/// One `saves set label` invocation.
fn save_set_label(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set label needs <set> <revision>",
                ));
            }
            let updated = label_save_revision(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &RevisionLabel {
                    label: label_text.as_deref(),
                    tags: &tags,
                    clear,
                },
            )?;
            if json
            {
                print_json_report(&updated)?;
                return Ok(());
            }
            println!(
                "{}: label {}{}",
                updated.id,
                updated.label.as_deref().unwrap_or("(none)"),
                if updated.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", updated.tags.join(", "))
                }
            );
            return Ok(());

}

/// One `saves set capture` invocation.
fn save_set_capture(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set capture needs a name"))?;
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let captured = capture_save_set(CaptureRequest {
                game_root: &game_root,
                name,
                roots: &sources,
                reason: &reason,
                source: "live",
                make_active: true,
                options: CaptureOptions::default(),
            })?;
            if json
            {
                print_json_report(&captured)?;
                return Ok(());
            }
            println!(
                "captured {} ({} file(s))",
                captured.id, captured.file_count
            );
            return Ok(());

}

/// One `saves set branch` invocation.
fn save_set_branch(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let description = options.description;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set branch needs <set> <revision> <new-name>",
                ));
            }
            let branched = branch_save_set(BranchSaveSet {
                game_root: &game_root,
                from: &positional[0],
                revision: &positional[1],
                new_name: &positional[THIRD_ARGUMENT_INDEX],
                description: description.as_deref(),
            })?;
            if json
            {
                print_json_report(&branched)?;
                return Ok(());
            }
            println!("branched into save set {}", branched.name);
            return Ok(());

}

/// One `saves set bind` invocation.
fn save_set_bind(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _profile = options.profile;
    let positional = options.positional;
    let game_root = options.game_root;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error("saves set bind needs <profile> <set>"));
            }
            if !is_save_set_present(&game_root, &positional[1])
            {
                return Err(usage_error(&format!(
                    "save set `{}` does not exist",
                    positional[1]
                )));
            }
            set_profile_save_set(
                &game_root,
                &safe_name(&positional[0]),
                Some(&positional[1]),
            )?;
            println!(
                "{} now uses save set {}",
                positional[0], positional[1]
            );
            return Ok(());

}

fn handle_save_set_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves set needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut profile: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut description: Option<String> = None;
    let mut reason = "manual capture".to_string();
    let mut label_text: Option<String> = None;
    let mut tags: Vec<String> = Vec::new();
    let mut capture_provider: Option<String> = None;
    let mut capture_format: Option<String> = None;
    let mut artifact_path: Option<PathBuf> = None;
    let mut from_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut from_live = false;
    let mut empty = false;
    let mut clear = false;
    let mut dry_run = false;
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--from-live" => from_live = true,
            "--empty" => empty = true,
            "--clear" => clear = true,
            "--dry-run" => dry_run = true,
            "--description" => {
                description = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--description needs text"))?,
                );
            }
            "--reason" => {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--label" => {
                label_text = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--label needs text"))?,
                );
            }
            "--tag" => {
                tags.push(
                    iter.next()
                        .ok_or_else(|| usage_error("--tag needs text"))?,
                );
            }
            "--provider" => {
                capture_provider = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--provider needs a name"))?,
                );
            }
            "--format" => {
                capture_format = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--format needs a name"))?,
                );
            }
            "--artifact" => {
                artifact_path = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--artifact needs a path"))?,
                ));
            }
            "--from-set" => {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    // Only gc previews. Every other subcommand took the flag and ignored it,
    // so a "dry run" created, imported or captured for real.
    if dry_run && subcommand != "gc"
    {
        return Err(AppError::Usage(format!(
            "saves set {subcommand} has no --dry-run; only `saves set gc` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "providers" => save_set_providers(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "list" => save_set_list(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "create" => save_set_create(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "show" => {
            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set show needs a name"))?;
            return show_save_set(&game_root, name, OutputMode::from_json(json));
        }
        "link" => save_set_link(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unlink" => save_set_unlink(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "diff" => save_set_diff(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "import" => save_set_import(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "gc" => save_set_gc(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "label" => save_set_label(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "capture" => save_set_capture(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "branch" => save_set_branch(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "bind" => save_set_bind(SaveSetCommandOptions { profile, save_roots, description, label_text, tags, capture_provider, capture_format, artifact_path, from_set, revision, positional, game_root, json, reason, from_live, empty, clear, dry_run }),

        "unbind" => {
            if clear || positional.len() == 1
            {
                let name = positional
                    .first()
                    .ok_or_else(|| usage_error("saves set unbind needs a profile"))?;
                set_profile_save_set(&game_root, &safe_name(name), None)?;
                println!("{name} no longer binds a save set");
                return Ok(());
            }
            Err(usage_error("saves set unbind takes one profile"))
        }
        other => Err(usage_error(&format!(
            "unknown saves set subcommand `{other}`; expected list, create, show, capture, import, branch, label, bind, unbind, or gc"
        ))),
    };
}

/// Print one save set's revisions, as JSON or as the human report.
fn show_save_set(game_root: &std::path::Path, name: &str, json: OutputMode) -> Result<(), AppError>
{
    let index = read_save_set_index(game_root, name)?;
    if json.is_json()
    {
        print_json_report(&index)?;
        return Ok(());
    }
    println!("save set: {}", index.name);
    println!("active: {}", index.active.as_deref().unwrap_or("(none)"));
    for revision in &index.revisions
    {
        let provider = revision
            .capture_provider
            .as_deref()
            .filter(|provider| *provider != "save-file")
            .map(|provider| {
                format!(
                    " via {provider}{}",
                    revision
                        .capture_format
                        .as_deref()
                        .map(|format| format!(" ({format})"))
                        .unwrap_or_default()
                )
            })
            .unwrap_or_default();
        println!(
            "  {} {} [{}] {} file(s) {}{}{}{}{}",
            revision.id,
            revision.reason,
            revision.source,
            revision.file_count,
            human_bytes(revision.total_bytes),
            revision
                .label
                .as_deref()
                .map(|label| format!(" — {label}"))
                .unwrap_or_default(),
            if revision.tags.is_empty()
            {
                String::new()
            }
            else
            {
                format!(" [{}]", revision.tags.join(", "))
            },
            provider,
            revision
                .parent
                .as_deref()
                .map(|parent| format!(" parent {parent}"))
                .unwrap_or_default()
        );
        if !revision.linked_artifacts.is_empty()
        {
            println!(
                "    artifacts: {}",
                revision
                    .linked_artifacts
                    .iter()
                    .map(|artifact| format!("{} ({})", artifact.provider, artifact.sha256))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if let Some(metadata) = &revision.save_metadata
        {
            println!(
                "    save: {}{}{}{}",
                metadata
                    .name
                    .as_deref()
                    .map(|name| format!("{name}, "))
                    .unwrap_or_default(),
                metadata
                    .money
                    .map(|money| format!("${money}, "))
                    .unwrap_or_default(),
                metadata
                    .missions
                    .map(|missions| format!("{missions} mission(s)"))
                    .unwrap_or_default(),
                if metadata.checksum_ok {
                    ""
                } else {
                    " (checksum mismatch)"
                }
            );
        }
    }
    return Ok(());
}

/// The parsed options one save-session subcommand runs on.
struct SaveSessionCommandOptions
{
    save_set: Option<String>,
    revision: Option<String>,
    profile: Option<String>,
    session_id: Option<String>,
    save_roots: Vec<PathBuf>,
    game_root: PathBuf,
    json: bool,
    backend: String,
    accept_live: bool,
    allow_cloud: bool,
    keep_live: bool,
}

/// One `save_session begin` invocation.
fn save_session_begin(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let save_set = options.save_set;
    let revision = options.revision;
    let profile = options.profile;
    let _session_id = options.session_id;
    let save_roots = options.save_roots;
    let game_root = options.game_root;
    let json = options.json;
    let backend = options.backend;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;

            let set = save_set
                .as_deref()
                .ok_or_else(|| usage_error("saves session begin needs --set <name>"))?;
            let (roots, adapter, profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let session = begin_save_session(BeginSaveSession {
                game_root: &game_root,
                save_set: set,
                revision: revision.as_deref(),
                profile: &profile_name,
                adapter: adapter.as_deref(),
                backend: &backend,
                roots: &sources,
                accept_external: accept_live,
                allow_cloud,
            })?;
            if json
            {
                print_json_report(&session)?;
                return Ok(());
            }
            println!("session: {}", session.session_id);
            println!("save set: {}", session.save_set);
            println!("revision: {}", session.revision);
            println!("state: {}", session.state);
            for note in &session.notes
            {
                println!("note: {note}");
            }
            return Ok(());

}

/// One `save_session end` invocation.
fn save_session_end(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let keep_live = options.keep_live;

            let ended = end_save_session(
                &game_root,
                session_id.as_deref(),
                if keep_live
                {
                    LiveSaves::Keep
                }
                else
                {
                    LiveSaves::Restore
                },
            )?;
            if json
            {
                print_json_report(&ended)?;
                return Ok(());
            }
            println!("session: {}", ended.session_id);
            println!("captured revision: {}", ended.captured_revision);
            if let Some(diff) = &ended.save_diff
            {
                println!(
                    "save changes: +{} -{} ~{} ({} unchanged)",
                    diff.added, diff.removed, diff.changed, diff.unchanged
                );
                if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
                {
                    println!(
                        "progress: money {} -> {}, missions {} -> {}",
                        before
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .money
                            .map(|money| format!("${money}"))
                            .unwrap_or_else(|| "?".to_string()),
                        before
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string()),
                        after
                            .missions
                            .map(|missions| missions.to_string())
                            .unwrap_or_else(|| "?".to_string())
                    );
                }
            }
            if ended.live_restored
            {
                println!("restored {} live file(s)", ended.restored_files);
            }
            else
            {
                println!("left the save set materialized");
            }
            return Ok(());

}

/// One `save_session recover` invocation.
fn save_session_recover(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;

            let reports = recover_save_sessions(&game_root)?;
            if json
            {
                print_json_report(&reports)?;
                return Ok(());
            }
            if reports.is_empty()
            {
                println!("no interrupted save session");
            }
            for report in reports
            {
                println!(
                    "{}: restored={} recovered={}{}",
                    report.session_id,
                    report.live_restored,
                    report.recovered_revision.as_deref().unwrap_or("(none)"),
                    if report.notes.is_empty()
                    {
                        String::new()
                    }
                    else
                    {
                        format!(" ({})", report.notes.join("; "))
                    }
                );
            }
            return Ok(());

}

fn handle_save_session_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("saves session needs a subcommand"))?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut save_set: Option<String> = None;
    let mut revision: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut backend = "environment".to_string();
    let mut session_id: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut keep_live = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--keep-live" => keep_live = true,
            "--set" => {
                save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--set needs a save-set name"))?,
                );
            }
            "--revision" => {
                revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision needs an id"))?,
                );
            }
            "--session" => {
                session_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--session needs an id"))?,
                );
            }
            "--backend" => {
                backend = iter
                    .next()
                    .ok_or_else(|| usage_error("--backend needs a name"))?;
            }
            "--save-root" => {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root needs a path"))?,
                ));
            }
            GAME_FLAG => {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            PROFILE_FLAG => {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?,
                ));
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    return match subcommand.as_str()
    {
        "begin" => save_session_begin(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "end" => save_session_end(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "recover" => save_session_recover(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        "list" => save_session_list(SaveSessionCommandOptions { save_set, revision, profile, session_id, save_roots, game_root, json, backend, accept_live, allow_cloud, keep_live }),

        other => Err(usage_error(&format!(
            "unknown saves session subcommand `{other}`; expected begin, end, recover, or list"
        ))),
    };
}

/// One `save_session list` invocation.
fn save_session_list(options: SaveSessionCommandOptions) -> Result<(), AppError>
{
    let _save_set = options.save_set;
    let _revision = options.revision;
    let _session_id = options.session_id;
    let game_root = options.game_root;
    let json = options.json;
    let _backend = options.backend;

            let sessions = list_sessions(&game_root);
            if json
            {
                print_json_report(&sessions)?;
                return Ok(());
            }
            if sessions.is_empty()
            {
                println!("(no save sessions)");
            }
            for session in sessions
            {
                println!(
                    "{} {} set={} revision={} state={}{}{}",
                    session.session_id,
                    session.backend,
                    session.save_set,
                    session.revision,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!(" exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            " +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                );
            }
            return Ok(());

}

fn print_saves_discovery(policy: &ResolvedSavePolicy) -> Result<(), AppError>
{
    let root = discover_save_root_for_adapter(policy.adapter, policy.save_root.as_deref())?;
    println!("save root: {}", root.display());
    let saves = scan_saves_for_adapter(&root, policy.adapter)?;
    if saves.is_empty()
    {
        println!("(no GTASAsf*.b saves)");
        return Ok(());
    }
    for save in saves
    {
        println!(
            "  {} slot={} {} bytes mtime={}",
            save.name,
            save.slot
                .map(|slot| slot.to_string())
                .unwrap_or_else(|| "?".to_string()),
            save.size,
            save.mtime_unix
        );
    }
    return Ok(());
}

fn print_saves_history(game_root: &Path) -> Result<(), AppError>
{
    let records = save_history(game_root);
    // Restores are their own append-only log; showing them with the snapshots
    // makes a restore (and the safety snapshot taken before it) auditable.
    let restores = restore_history(game_root);
    if records.is_empty() && restores.is_empty()
    {
        println!("(no save provenance recorded)");
        return Ok(());
    }
    let pruned = records
        .iter()
        .filter(|record| record.get("available") == Some(&serde_json::Value::Bool(false)))
        .count();
    for record in records
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    for record in restores
    {
        let text = serde_json::to_string_pretty(&record)
            .map_err(|err| AppError::Tool(format!("serialize save history: {err}")))?;
        println!("{text}");
    }
    print_pruned_snapshot_note(pruned);
    return Ok(());
}

fn handle_last_run_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = None;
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
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if json
    {
        let report = collect_doctor_report(&game_root)?;
        let value = serde_json::json!({
            "journal": report.latest_journal,
            "outcome": report.last_run,
            "environment_root": report.environment_root,
            "environment_session": report.latest_session,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize last run: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    return print_last_run(&game_root);
}

/// The parsed options one `backup` subcommand runs on.
struct BackupCommandRequest<'a>
{
    target: StateBackupTarget<'a>,
    json: bool,
    id: Option<String>,
    reason: String,
    yes: bool,
    keep: Option<usize>,
    orphans: bool,
}

/// One `backup create` invocation.
fn backup_create(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let _id = options.id;
    let reason = options.reason;
    let target = options.target;

            let reason = if reason.trim().is_empty()
            {
                "manual"
            }
            else
            {
                reason.as_str()
            };
            let entry = create_state_backup(target, reason, "manual")?;
            if json
            {
                print_json_report(&entry)?;
                return Ok(());
            }
            println!(
                "backup {}: {} file(s), {} byte(s), {}",
                entry.id, entry.files, entry.bytes, entry.reason
            );
            return Ok(());

}

/// One `backup list` invocation.
fn backup_list(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let _reason = options.reason;
    let target = options.target;

            if id.is_some()
            {
                return Err(usage_error("backup list takes no snapshot id"));
            }
            let entries = list_state_backups(target)?;
            if json
            {
                print_json_report(&entries)?;
                return Ok(());
            }
            if entries.is_empty()
            {
                println!("no state backups");
                return Ok(());
            }
            for entry in entries
            {
                println!(
                    "{}  {}  {} file(s), {} byte(s)  {}",
                    entry.id,
                    if entry.in_progress { "INCOMPLETE" } else { "ok" },
                    entry.files,
                    entry.bytes,
                    entry.reason
                );
                if let Some(error) = entry.error
                {
                    println!("  error: {error}");
                }
            }
            return Ok(());

}

/// One `backup verify` invocation.
fn backup_verify(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup verify needs a snapshot id"))?;
            let report = verify_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "backup {id}: {}{}",
                if report.ok { "ok" } else { "DAMAGED" },
                if report.in_progress { " (interrupted)" } else { "" }
            );
            for path in report.missing
            {
                println!("  missing: {path}");
            }
            for path in report.corrupt
            {
                println!("  corrupt: {path}");
            }
            return Ok(());

}

/// One `backup restore` invocation.
fn backup_restore(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let id = options.id;
    let yes = options.yes;
    let target = options.target;

            let id = id.ok_or_else(|| usage_error("backup restore needs a snapshot id"))?;
            if !yes
            {
                return Err(usage_error(
                    "backup restore replaces manager state; re-run with --yes",
                ));
            }
            let report = restore_state_backup(target, &id)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "restored {} file(s), removed {}{}; pre-restore backup {}",
                report.restored,
                report.removed,
                if report.removed == 1 { " file" } else { " files" },
                report.pre_restore
            );
            return Ok(());

}

/// One `backup prune` invocation.
fn backup_prune(options: BackupCommandRequest<'_>) -> Result<(), AppError>
{
    let json = options.json;
    let yes = options.yes;
    let keep = options.keep;
    let orphans = options.orphans;
    let target = options.target;

            if !yes
            {
                return Err(usage_error("backup prune moves old snapshots to trash; re-run with --yes"));
            }
            if orphans
            {
                let moved = prune_orphan_state_backups()?;
                if json
                {
                    print_json_report(&serde_json::json!({"orphan_stores_moved": moved}))?;
                    return Ok(());
                }
                println!("moved {moved} orphaned backup store(s) to backup trash");
                return Ok(());
            }
            let keep = keep.unwrap_or_else(crate::settings::state_backup_keep);
            let moved = prune_state_backups(target, keep)?;
            if json
            {
                print_state_prune_json(moved, keep)?;
                return Ok(());
            }
            print_state_prune_text(moved, keep);
            return Ok(());

}

/// Print the prune result as JSON.
fn print_state_prune_json(moved: usize, keep: usize) -> Result<(), AppError>
{
    print_json_report(&serde_json::json!({"moved": moved, "keep": keep}))?;
    return Ok(());
}

/// Print the prune result for a human reader.
fn print_state_prune_text(moved: usize, keep: usize)
{
    println!("pruned {moved} state backup(s), keeping {keep}");
}

fn handle_backup_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "list".to_string();
    let mut id: Option<String> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut global = false;
    let mut json = false;
    let mut yes = false;
    let mut orphans = false;
    let mut reason = String::new();
    let mut keep: Option<usize> = None;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--global" => global = true,
            "--orphans" => orphans = true,
            "--json" => json = true,
            "--yes" => yes = true,
            "--reason" =>
            {
                reason = iter
                    .next()
                    .ok_or_else(|| usage_error("--reason needs text"))?;
            }
            "--keep" =>
            {
                keep = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--keep needs a number"))?
                        .parse::<usize>()
                        .map_err(|err| usage_error(&format!("--keep needs a positive number: {err}")))?,
                );
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else if id.is_none()
                {
                    id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("backup takes at most one snapshot id"));
                }
            }
        }
    }
    let root = game_root.unwrap_or_else(default_game_root_path);
    let scope = if global
    {
        BackupScope::Global
    }
    else
    {
        BackupScope::Game
    };
    let target = backup_target(scope, &root);
    return match action.as_str()
    {
        "create" => backup_create(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "list" => backup_list(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "verify" => backup_verify(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "restore" => backup_restore(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        "prune" => backup_prune(BackupCommandRequest { target, json, id, reason, yes, keep, orphans }),

        _ => Err(usage_error(
            "backup supports `create`, `list`, `verify`, `restore` and `prune`",
        )),
    };
}

/// Which backup root this invocation targets.
enum BackupScope
{
    Global,
    Game,
}

/// Build the backup target for this invocation.
fn backup_target(scope: BackupScope, root: &Path) -> StateBackupTarget<'_>
{
    return match scope
    {
        BackupScope::Global => StateBackupTarget::Global,
        BackupScope::Game => StateBackupTarget::Game(root),
    };
}
fn handle_save_copy_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut positional: Vec<PathBuf> = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut blocks: Vec<usize> = Vec::new();
    let mut prefixes: Vec<String> = Vec::new();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves copy --block requires a number: {err}"))
                })?;
                blocks.push(number);
            }
            "--address" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves copy --address requires a prefix"));
                };
                prefixes.push(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(PathBuf::from(other)),
        }
    }
    if positional.len() != 2
    {
        return Err(usage_error("saves copy needs a source save and a target save"));
    }
    let output = output.ok_or_else(|| usage_error("saves copy needs --output <new>"))?;
    let (source, target) = match positional.as_slice()
    {
        [source, target] => (source.clone(), target.clone()),
        _ => return Err(usage_error("saves copy needs a source save and a target save")),
    };
    let report = copy_state(&source, &target, &output, &blocks, &prefixes)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("target: {} ({})", report.target, report.target_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    for item in &report.copied
    {
        println!("  copied {item}");
    }
    for note in &report.notes
    {
        println!("  note: {note}");
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

fn handle_save_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut list = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--list" => list = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves preset --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    if list
    {
        let presets = preset_list();
        if json
        {
            print_json_report(&serde_json::json!(presets))?;
            return Ok(());
        }
        for preset in presets
        {
            println!("{:<24} {}", preset.name, preset.description);
        }
        return Ok(());
    }
    if paths.len() != 2
    {
        return Err(usage_error(
            "saves preset needs a save file and a preset name (or --list)",
        ));
    }
    let (path, name) = match paths.as_slice()
    {
        [path, name] => (
            path.clone(),
            name.to_string_lossy().trim_start_matches("--").to_string(),
        ),
        _ => return Err(usage_error("saves preset needs a save file and a preset name")),
    };
    let save = read_save(&path)?;
    let edits = preset_edits(&save, &name)?;
    let report = edit_save(&path, output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "preset": name,
            "report": report,
        }))?;
        return Ok(());
    }
    println!("preset: {name}");
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}
/// CLI defaults and progress arithmetic.
const SAVE_SET_ARGUMENTS: usize = 2;
const PROGRESS_PERCENT: u64 = 100;
const PROGRESS_DECILE: u64 = 10;
const DEFAULT_KEEP_VERSIONS: usize = 3;
const DEFAULT_KEEP_RECORDS: usize = 20;
/// `update check` / `update status`: the offline update core plus (later)
/// network providers. Both print the same report.
fn handle_game_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--refresh" => {}
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let refresh = refresh_game_version(&game_root)?;
    let evaluated = if refresh.changed
    {
        evaluate_all_game_compat(&game_root, &refresh.info)
    }
    else
    {
        Vec::new()
    };
    let incompatible = evaluated
        .iter()
        .filter(|(_, evaluation)| {
            evaluation.status == GameCompatStatus::ExplicitIncompatible
        })
        .count();
    if json
    {
        let mut value = serde_json::to_value(&refresh)
            .map_err(|err| AppError::Tool(format!("serialize game version: {err}")))?;
        if refresh.changed
        {
            value["compatibility_rechecked"] = serde_json::json!(evaluated.len());
            value["explicitly_incompatible"] = serde_json::json!(incompatible);
        }
        print_json_report(&value)?;
        return Ok(());
    }
    println!("game version: {}", refresh.info.display);
    println!("adapter: {}", refresh.info.adapter);
    println!("variant: {}", refresh.info.variant);
    if let Some(numeric) = &refresh.info.numeric_version
    {
        println!("numeric version: {numeric}");
    }
    if let Some(build) = refresh.info.build_id
    {
        println!("steam build: {build}");
    }
    println!("generation: {}", refresh.info.generation);
    if refresh.changed
    {
        println!(
            "game updated from {}",
            refresh
                .previous_display
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string())
        );
        println!(
            "compatibility re-evaluated for {} mod(s){}",
            evaluated.len(),
            if incompatible > 0
            {
                format!("; {incompatible} explicitly incompatible")
            }
            else
            {
                String::new()
            }
        );
    }
    return Ok(());
}

fn handle_overwrites_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("overwrites takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let states = collect_overwrite_states(&game_root, &profile)?;
    if json
    {
        print_json_report(&states)?;
        return Ok(());
    }
    println!("overwrites for {profile}:");
    for (id, state) in &states
    {
        if !state.overwrites_others && !state.overwritten
        {
            continue;
        }
        let direction = if state.both
        {
            "both"
        }
        else if state.overwrites_others
        {
            "overrides"
        }
        else
        {
            "overridden"
        };
        let extent = if state.full
        {
            "full"
        }
        else if state.partial
        {
            "partial"
        }
        else
        {
            "clean"
        };
        println!(
            "  {}: wins={} losses={} undecided={} provided={} [{direction}, {extent}]",
            id,
            state.wins,
            state.losses,
            state.undecided,
            state.provided
        );
        for example in &state.win_examples
        {
            println!("    wins: {example}");
        }
        for example in &state.loss_examples
        {
            println!("    loses: {example}");
        }
    }
    return Ok(());
}

/// The parsed options one operation subcommand runs on.
struct OperationCommandOptions
{
    digest: Option<String>,
    as_id: Option<String>,
    patch_file: Option<PathBuf>,
    game_root: PathBuf,
    json: bool,
    include_all_options: OptionSelection,
    positional: Vec<String>,
}

/// One `operation list` invocation.
fn operation_list(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if !positional.is_empty()
            {
                return Err(usage_error("operation list takes no positional argument"));
            }
            let operations = list_operations(&game_root);
            if json
            {
                print_json_report(&serde_json::json!({
                    "operations": operations,
                }))?;
                return Ok(());
            }
            if operations.is_empty()
            {
                println!("no operations recorded");
                return Ok(());
            }
            for operation in &operations
            {
                println!(
                    "{}  {:?}  {}  {} `{}`",
                    operation.id,
                    operation.state,
                    operation.kind,
                    operation.subject.target,
                    operation.subject.plan_id
                );
                if let Some(proposal) = &operation.proposal
                {
                    println!(
                        "  authorization digest: {}",
                        proposal.authorization_digest
                    );
                }
            }
            return Ok(());

}

/// One `operation propose-patch` invocation.
fn operation_propose_patch(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let patch_file = options.patch_file;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != SAVE_SET_ARGUMENTS
            {
                return Err(usage_error(
                    "operation propose-patch needs a profile and a target path",
                ));
            }
            let file = patch_file.as_deref().ok_or_else(|| {
                usage_error("operation propose-patch needs --file <patch.json>")
            })?;
            let text = read_capped(file, MAX_CONTROL_FILE_BYTES)
                .with_context(|| format!("read patch proposal {}", file.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .map_err(|err| usage_error(&format!("invalid patch proposal: {err}")))?;
            let operations = match value
            {
                serde_json::Value::Array(operations) => operations,
                serde_json::Value::Object(mut object) =>
                {
                    object
                        .remove("operations")
                        .and_then(|value| value.as_array().cloned())
                        .ok_or_else(|| {
                            usage_error(
                                "patch proposal object needs an `operations` array",
                            )
                        })?
                }
                _ =>
                {
                    return Err(usage_error(
                        "patch proposal must be an array of operations or an object with `operations`",
                    ));
                }
            };
            let report = propose_patch_operation(
                &game_root,
                &positional[0],
                &positional[1],
                operations,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("patch digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

fn operation_apply_patch(options: OperationCommandOptions) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation apply-patch needs one operation id"));
            }
            let operation_id = &positional[0];
            require_authorized_patch(&game_root, operation_id)?;
            begin_operation_execution(&game_root, operation_id)?;
            let result = apply_patch_operation(&game_root, operation_id);
            return match result
            {
                Ok(applied) => report_patch_applied(
                    &game_root,
                    operation_id,
                    OutputMode::from_json(json),
                    applied,
                ),

                Err(err) =>
                {
                    let _ = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("patch execution failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                    let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "patch execution did not complete".to_string(),
            evidence: Vec::new(),
        },
        );
                    Err(err)
                }
            };

}

/// One `operation apply-patch` invocation.
/// Record a completed patch application and print the result.
fn report_patch_applied(
    game_root: &Path,
    operation_id: &str,
    json: OutputMode,
    applied: usize,
) -> Result<(), AppError>
{
            if let Err(err) = finish_operation_execution(
game_root,
operation_id,
ExecutionRecord {
    failed: false,
    summary: format!("applied {applied} patch operation(s)"),
    evidence: Vec::new(),
},
)
            {
                log_warn!("could not record patch execution: {err}");
            }
            if let Err(err) = record_operation_verification(
game_root,
operation_id,
VerificationRecord {
    verified: true,
    summary: "the written profile contains the proposed patch operations".to_string(),
    evidence: Vec::new(),
},
)
            {
                log_warn!("could not record patch verification: {err}");
            }
            if json.is_json()
            {
                print_json_report(&serde_json::json!({
                    "operation": operation_id,
                    "applied": applied,
                    "verified": true,
                }))?;
                return Ok(());
            }
            println!("applied {applied} patch operation(s) via {operation_id}");
            return Ok(());
}

/// One `operation propose-deploy` invocation.
fn operation_propose_deploy(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-deploy needs one package path",
                ));
            }
            let report = propose_deploy_operation(
                &game_root,
                Path::new(&positional[0]),
                include_all_options,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

fn handle_operation_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter.next().ok_or_else(|| {
        usage_error(
            "operation needs a subcommand: propose-update, propose-rollback, propose-import, propose-deploy, propose-patch, apply-patch, list, authorize or show",
        )
    })?;
    let mut game_root = default_game_root_path();
    let mut json = false;
    let mut digest: Option<String> = None;
    let mut as_id: Option<String> = None;
    let mut patch_file: Option<PathBuf> = None;
    let mut include_all_options = OptionSelection::DeclaredOnly;
    let mut positional = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--all-options" => include_all_options = OptionSelection::IncludeAll,
            "--file" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--file requires a path"));
                };
                patch_file = Some(PathBuf::from(value));
            }
            "--as-id" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--as-id requires a mod id"));
                };
                as_id = Some(value);
            }
            "--digest" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--digest requires a value"));
                };
                digest = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "list" => operation_list(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-patch" => operation_propose_patch(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "apply-patch" => operation_apply_patch(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-deploy" => operation_propose_deploy(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-import" => operation_propose_import(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-rollback" => operation_propose_rollback(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "propose-update" => operation_propose_update(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "authorize" => operation_authorize(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        "show" => operation_show(OperationCommandOptions { digest, as_id, patch_file, game_root, json, include_all_options, positional }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown operation subcommand `{other}`; expected propose-update, propose-rollback, propose-import, propose-deploy, propose-patch, apply-patch, list, authorize or show"
            )))
        }
    };
}

/// One `operation propose-import` invocation.
fn operation_propose_import(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let as_id = options.as_id;
    let game_root = options.game_root;
    let json = options.json;
    let include_all_options = options.include_all_options;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-import needs one package path",
                ));
            }
            let report = propose_import_operation(
                &game_root,
                Path::new(&positional[0]),
                as_id.as_deref(),
                include_all_options,
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  import {} as `{}`{}",
                        item.download_sha256.as_deref().unwrap_or("(unknown)"),
                        item.mod_id,
                        if item.include { "" } else { " (excluded)" }
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-rollback` invocation.
fn operation_propose_rollback(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-rollback needs one update batch id",
                ));
            }
            let report = propose_rollback_operation(&game_root, &positional[0])?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("batch digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version
                    );
                }
                for skip in &proposal.skipped
                {
                    println!("  skipped: {skip}");
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation propose-update` invocation.
fn operation_propose_update(options: OperationCommandOptions) -> Result<(), AppError>
{
    let _digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error(
                    "operation propose-update needs one update plan id",
                ));
            }
            let report = propose_update_operation(&game_root, &positional[0])?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            let operation = &report.operation;
            println!("operation: {}", operation.id);
            println!("state: {:?}", operation.state);
            println!("record: {}", report.path);
            if let Some(proposal) = &operation.proposal
            {
                println!("authorization digest: {}", proposal.authorization_digest);
                println!("plan digest: {}", proposal.plan_digest);
                for item in &proposal.items
                {
                    println!(
                        "  {} {} -> {}{}",
                        item.mod_id,
                        item.from_version.as_deref().unwrap_or("?"),
                        item.to_version,
                        item.download_sha256
                            .as_deref()
                            .map(|digest| format!("  {digest}"))
                            .unwrap_or_else(|| "  (needs a local archive)".to_string())
                    );
                }
            }
            println!(
                "authorize with: operation authorize {} --digest <authorization digest>",
                operation.id
            );
            return Ok(());

}

/// One `operation authorize` invocation.
fn operation_authorize(options: OperationCommandOptions) -> Result<(), AppError>
{
    let digest = options.digest;
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation authorize needs one operation id"));
            }
            let digest = digest.ok_or_else(|| {
                usage_error("operation authorize needs --digest <authorization digest>")
            })?;
            let report = authorize_operation(&game_root, &positional[0], &digest)?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "operation: {}  state: {:?}",
                report.operation.id, report.operation.state
            );
            println!("record: {}", report.path);
            return Ok(());

}

/// One `operation show` invocation.
fn operation_show(options: OperationCommandOptions) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let positional = options.positional;

            if positional.len() != 1
            {
                return Err(usage_error("operation show needs one operation id"));
            }
            let operation = read_operation(&game_root, &positional[0])?;
            if json
            {
                print_json_report(&operation)?;
                return Ok(());
            }
            println!("operation: {}  state: {:?}", operation.id, operation.state);
            println!(
                "kind: {}  profile: {}  plan: {}",
                operation.kind, operation.subject.profile, operation.subject.plan_id
            );
            for phase in &operation.phases
            {
                println!(
                    "  {:?}  {:?}  {}",
                    phase.kind, phase.outcome, phase.summary
                );
                for evidence in &phase.evidence
                {
                    println!("    {evidence}");
                }
            }
            return Ok(());

}

fn handle_update_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("update needs a subcommand; try `update check`"))?;
    return match subcommand.as_str()
    {
        "check" => handle_update_check_command(iter.collect()),
        "status" => handle_update_status_command(iter.collect()),
        "source" => handle_update_source_command(iter.collect()),
        "detect" => handle_update_detect_command(iter.collect()),
        "confirm" => handle_update_confirm_command(iter.collect()),
        "plan" => handle_update_plan_command(iter.collect()),
        "all" => handle_update_all_command(iter.collect()),
        "apply" => handle_update_apply_command(iter.collect()),
        "rollback-batch" => handle_update_rollback_batch_command(iter.collect()),
        "gc" => handle_update_gc_command(iter.collect()),
        "auth" => handle_update_auth_command(iter.collect()),
        "providers" => handle_update_providers_command(iter.collect()),
        other => Err(usage_error(&format!(
            "unknown update subcommand `{other}`; expected check, status, providers, source, plan, all, apply, rollback-batch, gc or auth"
        ))),
    };
}

/// List the update providers and the capabilities the package lifecycle can
/// rely on (direct download, credentials, conditional GET).
fn handle_update_providers_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other =>
            {
                return Err(usage_error(&format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let providers = provider_descriptors();
    if json
    {
        print_json_report(&providers)?;
        return Ok(());
    }
    for provider in providers
    {
        println!(
            "{:<8} {:<20} direct_download={} credential={} conditional_get={}",
            provider.kind,
            provider.display,
            provider.direct_download,
            provider.requires_credential,
            provider.conditional_get
        );
        println!("         {}", provider.notes);
    }
    return Ok(());
}

/// `update auth status|set|clear` manages the Nexus API key. The key value is
/// read from stdin for `set` and is never printed, logged, or echoed back.
/// Report whether a Nexus API key is stored and where it came from.
fn report_auth_status(json: bool) -> Result<(), AppError>
{
    let secret = nexus_api_key();
    let key = secret.value;
    let source = secret.source;
    let configured = key.is_some();
    if source == "environment"
    {
        log_warn!(
            "the Nexus API key comes from the environment; prefer `update auth set` so it lives in Windows Credential Manager"
        );
    }
    if json
    {
        println!(
            "{}",
            serde_json::json!({
                "configured": configured,
                "source": source,
            })
        );
    }
    else if configured
    {
        println!("Nexus API key: configured ({source})");
    }
    else
    {
        println!(
            "Nexus API key: not configured; run `update auth set` and paste the key on stdin"
        );
    }
    return Ok(());

}

/// Read a Nexus API key from stdin and store it in the credential store.
fn store_auth_key(json: bool) -> Result<(), AppError>
{
    let key = io::read_to_string(io::stdin())
        .map_err(|err| AppError::Tool(format!("could not read the key from stdin: {err}")))?;
    set_nexus_api_key(&key)?;
    if json
    {
        println!("{}", serde_json::json!({ "configured": true }));
    }
    else
    {
        println!("Nexus API key stored in Windows Credential Manager");
    }
    return Ok(());

}

fn handle_update_auth_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "status" | "set" | "clear" =>
            {
                if action.is_some()
                {
                    return Err(usage_error("update auth takes one action"));
                }
                action = Some(argument);
            }
            "--json" => json = true,
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let action = action.unwrap_or_else(|| "status".to_string());
    return match action.as_str()
    {
        "status" => report_auth_status(json),

        "set" => store_auth_key(json),

        "clear" =>
        {
            clear_nexus_api_key()?;
            if json
            {
                println!("{}", serde_json::json!({ "configured": false }));
            }
            else
            {
                println!(
                    "Nexus API key cleared; an environment fallback may still be configured"
                );
            }
            Ok(())
        }
        // rust-panic: allow: the caller dispatches only the three action words this match names
        _ => unreachable!("action is one of status, set, clear"),
    };
}

/// `update status` reads the last check's cache; it never queries a provider.
fn handle_update_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let cache = read_update_cache(&game_root);
    if json
    {
        let items: Vec<&UpdateCheckItem> = cache.values().collect();
        print_json_report(&items)?;
        return Ok(());
    }
    println!("cached: {} mod(s)", cache.len());
    for item in cache.values()
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    return Ok(());
}

fn handle_update_detect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut write = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
            "--write" => write = true,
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update detect takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update detect takes a mod id or --all, not both"));
    }
    if id.is_none() && !all
    {
        return Err(usage_error("update detect needs a mod id or --all"));
    }
    let report = detect_update_sources(
        &game_root,
        id.as_deref(),
        if write
        {
            DryRun::Apply
        }
        else
        {
            DryRun::Check
        },
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    if report.candidates.is_empty()
    {
        println!("no Nexus or GitHub update-source candidates found");
    }
    for candidate in &report.candidates
    {
        println!(
            "{}: {} source from {}",
            candidate.mod_id, candidate.source.kind, candidate.evidence
        );
        if !write
        {
            println!(
                "  store it unconfirmed with `update detect {} --write`",
                candidate.mod_id
            );
        }
    }
    for line in &report.skipped
    {
        println!("skipped: {line}");
    }
    if write
    {
        println!(
            "stored {} unconfirmed source(s); confirm with `update confirm <id>`",
            report.written.len()
        );
    }
    else if !report.candidates.is_empty()
    {
        println!("nothing written; add --write to store the candidates");
    }
    return Ok(());
}

fn handle_update_confirm_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut all = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => all = true,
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
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("update confirm takes one mod id or --all"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if id.is_some() && all
    {
        return Err(usage_error("update confirm takes a mod id or --all, not both"));
    }
    let ids: Vec<String> = if all
    {
        let mods_root = state_directory(&game_root).join("mods");
        confirmed_source_ids(&mods_root)
    }
    else
    {
        vec![id.ok_or_else(|| usage_error("update confirm needs a mod id or --all"))?]
    };
    let mut confirmed: Vec<(String, ModUpdateSource)> = Vec::new();
    for mod_id in ids
    {
        match confirm_mod_update_source(&game_root, &mod_id)?
        {
            Some(source) =>
            {
                if !json
                {
                    println!("confirmed {mod_id}: {} source", source.kind);
                }
                confirmed.push((mod_id, source));
            }
            None =>
            {
                if !json
                {
                    println!("{mod_id}: no stored update source to confirm");
                }
            }
        }
    }
    if json
    {
        let rows: Vec<serde_json::Value> = confirmed
            .iter()
            .map(|(mod_id, source)| {
                serde_json::json!({
                    "mod_id": mod_id,
                    "kind": source.kind,
                    "page_url": source.page_url,
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&serde_json::json!({
            "confirmed": rows,
        }))
        .map_err(|err| AppError::Tool(format!("serialize confirm report: {err}")))?;
        println!("{text}");
    }
    return Ok(());
}

fn handle_update_source_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut page_url: Option<String> = None;
    let mut latest: Option<String> = None;
    let mut nexus_game: Option<String> = None;
    let mut nexus_id: Option<u64> = None;
    let mut github: Option<String> = None;
    let mut tag_pattern: Option<String> = None;
    let mut asset_pattern: Option<String> = None;
    let mut version_pattern: Option<String> = None;
    let mut policy: Option<String> = None;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--kind" => kind = iter.next(),
            "--url" => page_url = iter.next(),
            "--latest" => latest = iter.next(),
            "--nexus-game" => nexus_game = iter.next(),
            "--nexus-id" => {
                nexus_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--nexus-id needs a number"))?
                        .parse()
                        .map_err(|err| usage_error(&format!("--nexus-id needs a number: {err}")))?,
                );
            }
            "--github" => github = iter.next(),
            "--tag" => tag_pattern = iter.next(),
            "--asset" => asset_pattern = iter.next(),
            "--pattern" => version_pattern = iter.next(),
            "--policy" => policy = iter.next(),
            "--clear" => clear = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("update source takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("update source needs a mod id"))?;
    if clear
    {
        let path = set_mod_update_source(&game_root, &id, None)?;
        println!("cleared update source: {}", path.display());
        return Ok(());
    }
    let kind = kind.unwrap_or_else(|| "manual".to_string());
    if !matches!(kind.as_str(), "manual" | "nexus" | "github" | "page")
    {
        return Err(usage_error(
            "update source --kind must be manual, nexus, github or page",
        ));
    }
    if kind == "manual" && latest.is_none()
    {
        return Err(usage_error(
            "a manual source needs --latest VERSION (use `mod version --set` for the installed version)",
        ));
    }
    if kind == "nexus" && nexus_id.is_none()
    {
        return Err(usage_error("a Nexus source needs --nexus-id"));
    }
    if kind == "github" && github.is_none()
    {
        return Err(usage_error("a GitHub source needs --github owner/repo"));
    }
    if kind == "page" && page_url.is_none()
    {
        return Err(usage_error("a page source needs --url"));
    }
    let mut source = ModUpdateSource {
        kind: kind.clone(),
        page_url,
        manual_latest_version: latest,
        nexus_game,
        nexus_mod_id: nexus_id,
        tag_pattern,
        asset_pattern,
        version_pattern,
        confirmed: true,
        ..Default::default()
    };
    if let Some(github) = github
    {
        let (owner, repo) = github
            .split_once('/')
            .ok_or_else(|| usage_error("--github needs owner/repo"))?;
        source.github_owner = Some(owner.to_string());
        source.github_repo = Some(repo.to_string());
    }
    let path = set_mod_update_source(&game_root, &id, Some(&source))?;
    if let Some(mode) = policy
    {
        let mode = mode.to_ascii_lowercase();
        if !matches!(mode.as_str(), "auto" | "notify" | "pinned" | "manual")
        {
            return Err(usage_error(
                "update source --policy must be auto, notify, pinned or manual",
            ));
        }
        let policy = ModUpdatePolicy {
            mode,
            include_dependencies: true,
            allow_prerelease: false,
        };
        set_mod_update_policy(&game_root, &id, Some(&policy))?;
    }
    if json
    {
        let value = serde_json::json!({
            "id": id,
            "update_source": source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize update source: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("update source: {}", path.display());
    println!("kind: {}", kind);
    return Ok(());
}

fn ranges_from_variants(adapter: Option<&str>, value: &str) -> Vec<GameVersionRange>
{
    return split_list(value)
        .into_iter()
        .map(|variant| GameVersionRange {
            adapter: adapter.map(str::to_string),
            variants: vec![variant],
            ..Default::default()
        })
        .collect();
}

fn split_list(value: &str) -> Vec<String>
{
    return value
        .split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| item.to_string())
        .collect();
}

/// `mod compat <id>`: show or set the game-version ranges a mod supports. This
/// is the explicit/manual layer; readme heuristics feed the same structure later.
/// Mod ids that already name a confirmed update source.
fn confirmed_source_ids(mods_root: &Path) -> Vec<String>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Vec::new();
    };
    let mut ids = Vec::new();
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        let Ok(config) = read_mod_config_json(&path) else {
            continue;
        };
        if config.update_source.is_some()
        {
            ids.push(config.id);
        }
    }
    ids.sort();
    return ids;
}

fn handle_mod_compat_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut supported: Option<String> = None;
    let mut unsupported: Option<String> = None;
    let mut mode: Option<String> = None;
    let mut build_range: Option<String> = None;
    let mut adapter: Option<String> = None;
    let mut check = false;
    let mut detect = false;
    let mut all = false;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--supported" => supported = iter.next(),
            "--unsupported" => unsupported = iter.next(),
            "--mode" => mode = iter.next(),
            "--build-range" => build_range = iter.next(),
            "--adapter" => adapter = iter.next(),
            "--check" => check = true,
            "--detect" => detect = true,
            "--all" => all = true,
            "--clear" => clear = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod compat takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    if all
    {
        if !detect
        {
            return Err(usage_error("mod compat --all needs --detect"));
        }
        let mods_root = state_directory(&game_root).join("mods");
        let (scanned, with_metadata) = scan_mods_compat(&game_root, &mods_root)?;
        if json
        {
            let value = serde_json::json!({
                "scanned": scanned,
                "with_metadata": with_metadata,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!(
            "scanned {scanned} source tree(s); {with_metadata} now have compatibility metadata"
        );
        return Ok(());
    }
    let id = id.ok_or_else(|| usage_error("mod compat needs a mod id"))?;
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let mut config = read_mod_config_json(&path)?;
    if clear
    {
        let removed = set_mod_game_compatibility(&game_root, &id, None)?;
        if json
        {
            let value = serde_json::json!({
                "id": id,
                "cleared": true,
            });
            print_json_report(&value)?;
            return Ok(());
        }
        println!("cleared compatibility metadata: {}", removed.display());
        return Ok(());
    }
    if detect
    {
        let source_root = config
            .source_root
            .clone()
            .filter(|path| path.is_dir())
            .ok_or_else(|| usage_error("this mod has no extracted source to scan"))?;
        apply_readme_compat_heuristic(&game_root, &config.id, &source_root)?;
        config = read_mod_config_json(&path)?;
    }
    let setting = supported.is_some()
        || unsupported.is_some()
        || mode.is_some()
        || build_range.is_some();
    if !setting
    {
        let evaluation = if check
        {
            let refresh = refresh_game_version(&game_root)?;
            Some(evaluate_mod_game_compat(&config, &refresh.info))
        }
        else
        {
            None
        };
        if json
        {
            let value = serde_json::json!({
                "id": config.id,
                "game_compatibility": config.game_compatibility,
                "evaluation": evaluation,
            });
            let text = serde_json::to_string_pretty(&value)
                .map_err(|err| AppError::Tool(format!("serialize compatibility: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!("mod: {}", config.id);
        match config.game_compatibility
        {
            Some(compatibility) => {
                println!("compatibility: {}", compatibility.mode);
                for range in &compatibility.supported
                {
                    println!(
                        "  supported  : {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
                for range in &compatibility.unsupported
                {
                    println!(
                        "  unsupported: {}",
                        range.label.clone().unwrap_or_else(|| {
                            range.variants.join(",")
                        })
                    );
                }
            }
            None => println!("compatibility: (not declared)"),
        }
        if let Some(evaluation) = &evaluation
        {
            println!(
                "evaluated: {:?} (policy {}, explicit {})",
                evaluation.status, evaluation.policy, evaluation.explicit
            );
            println!("  {}", evaluation.reason);
            if let Some(evidence) = &evaluation.evidence
            {
                println!("  evidence: {evidence}");
            }
        }
        return Ok(());
    }
    let mode = mode.unwrap_or_else(|| "warn".to_string());
    if !matches!(mode.as_str(), "warn" | "block")
    {
        return Err(usage_error("mod compat --mode must be warn or block"));
    }
    let mut supported_ranges =
        supported.as_deref().map(|value| ranges_from_variants(adapter.as_deref(), value));
    let mut unsupported_ranges = unsupported
        .as_deref()
        .map(|value| ranges_from_variants(adapter.as_deref(), value));
    if let Some(build_range) = build_range
    {
        let (min, max) = build_range
            .split_once("..")
            .ok_or_else(|| usage_error("--build-range needs MIN..MAX"))?;
        let range = GameVersionRange {
            adapter,
            min_build: min.trim().parse().ok(),
            max_build: max.trim().parse().ok(),
            ..Default::default()
        };
        supported_ranges.get_or_insert_with(Vec::new).push(range);
    }
    let compatibility = ModGameCompatibility {
        supported: supported_ranges.unwrap_or_default(),
        unsupported: unsupported_ranges.take().unwrap_or_default(),
        mode,
        origin: "manual".to_string(),
        confidence: 1.0,
        evidence: None,
        confirmed: true,
    };
    let path = set_mod_game_compatibility(&game_root, &id, Some(&compatibility))?;
    println!("compatibility: {}", path.display());
    return Ok(());
}

/// Apply the readme compatibility heuristic to every mod with a source tree.
fn scan_mods_compat(game_root: &Path, mods_root: &Path) -> Result<(usize, usize), AppError>
{
    let Ok(entries) = fs::read_dir(mods_root) else {
        return Ok((0, 0));
    };
    let mut scanned = 0usize;
    let mut with_metadata = 0usize;
    for entry in entries.flatten()
    {
        let path = entry.path().join("mod.json");
        if !path.is_file()
        {
            continue;
        }
        let config = read_mod_config_json(&path)?;
        let Some(root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            continue;
        };
        apply_readme_compat_heuristic(game_root, &config.id, &root)?;
        scanned += 1;
        if read_mod_config_json(&path)?
            .game_compatibility
            .is_some()
        {
            with_metadata += 1;
        }
    }
    return Ok((scanned, with_metadata));
}

/// `environment build|status|verify <profile>`: the copy-on-write game root.
/// Building never writes to the base install; verification reports drift.
fn handle_mod_versions_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod versions takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod versions needs a mod id"))?;
    let entries = list_mod_versions(&game_root, &id)?;
    if json
    {
        print_json_report(&entries)?;
        return Ok(());
    }
    if entries.is_empty()
    {
        println!("no captured versions for {id}");
        return Ok(());
    }
    println!("captured versions for {id}:");
    for entry in &entries
    {
        println!(
            "  {}  {}  {}  {} file(s)  {}",
            entry.key,
            human_datetime(entry.captured_unix),
            entry.reason,
            entry.files,
            entry
                .release_version
                .clone()
                .unwrap_or_else(|| "(version unknown)".to_string())
        );
    }
    return Ok(());
}

fn handle_mod_rollback_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut to: Option<String> = None;
    let mut yes = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--to" => to = iter.next(),
            "--yes" => yes = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod rollback takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod rollback needs a mod id"))?;
    if !yes
    {
        return Err(usage_error(
            "mod rollback changes the imported version; re-run with --yes (or use `mod versions` to inspect)",
        ));
    }
    let key = match to
    {
        Some(key) => key,
        None => {
            let entries = list_mod_versions(&game_root, &id)?;
            entries
                .last()
                .map(|entry| entry.key.clone())
                .ok_or_else(|| usage_error("this mod has no captured versions to roll back to"))?
        }
    };
    let report = {
        let _lock = acquire_run_lock(&game_root)?;
        restore_mod_version(&game_root, &id, &key)?
    };
    // Rebuilding takes the run lock itself; holding the restore's lock made
    // every rebuild refuse as "another run is already in progress".
    redeploy_cow_after_rollback(&game_root, &id);
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("rolled back {} to {}", report.mod_id, report.restored_key);
    if let Some(captured) = &report.captured_current
    {
        println!("captured the previous current version as {captured}");
    }
    println!("redeploy or rebuild the profile environment to use the restored version");
    return Ok(());
}

/// After a library rollback, rebuild the active profile's COW environment so the
/// next launch uses the restored version. Native profiles have no environment.
/// The active profile is the one every other command uses: the selected one,
/// or the default when none was ever selected.
fn redeploy_cow_after_rollback(game_root: &Path, mod_id: &str)
{
    let active = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{active}.json"));
    let Ok(profile) = read_profile_json(&profile_path) else {
        return;
    };
    if !profile.mods.iter().any(|entry| entry.id == mod_id)
    {
        return;
    }
    let Ok(status) = environment_status(game_root, &active) else {
        return;
    };
    if !status.built
    {
        return;
    }
    match rebuild_environment(game_root, &active)
    {
        Ok(report) => println!(
            "rebuilt environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        ),
        Err(err) => println!("warning: environment not rebuilt: {err}"),
    }
}

fn print_json_report<Payload: Serialize>(value: &Payload) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(value)
        .map_err(|err| AppError::Tool(format!("serialize report: {err}")))?;
    println!("{text}");
    return Ok(());
}

fn handle_update_plan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut mod_id: Option<String> = None;
    let mut excludes: BTreeSet<String> = BTreeSet::new();
    let mut include_dependencies = true;
    let mut profile_only = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--mod" => mod_id = iter.next(),
            "--exclude" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--exclude needs a mod id"))?;
                excludes.insert(value);
            }
            "--no-dependencies" => include_dependencies = false,
            "--profile-only" => profile_only = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("update plan takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: mod_id.as_deref(),
        include_dependencies,
        profile_only,
    })?;
    if !excludes.is_empty()
    {
        for item in &mut plan.items
        {
            if excludes.contains(&item.mod_id)
            {
                item.include = false;
            }
        }
        write_update_plan(&game_root, &plan)?;
    }
    if json
    {
        print_json_report(&plan)?;
        return Ok(());
    }
    print_update_plan_text(&plan);
    return Ok(());
}

fn handle_update_all_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut scope = "imported".to_string();
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut dry_run = false;
    let mut stop_on_error = crate::settings::is_update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--scope" => {
                scope = iter
                    .next()
                    .ok_or_else(|| usage_error("--scope needs imported or profile"))?
            }
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("update all takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    if !matches!(scope.as_str(), "imported" | "profile")
    {
        return Err(usage_error("update all --scope must be imported or profile"));
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: scope == "profile",
    })?;
    if !yes || dry_run
    {
        if json
        {
            print_json_report(&plan)?;
        }
        else
        {
            print_update_plan_text(&plan);
            if !yes
            {
                println!("review only; re-run with --yes (and --archive id=path for local files) to apply");
            }
        }
        return Ok(());
    }
    let archives = parse_archives(&archive_values)?;
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let report = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: true,
        stop_on_error,
        progress: Some(&printer),
    })?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "batch: {}  status: {}",
        report.batch.batch_id, report.batch.status
    );
    for item in &report.batch.items
    {
        println!(
            "  {}  {} -> {}  {}{}",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            item.status,
            item.error
                .as_ref()
                .map(|error| format!("  ({error})"))
                .unwrap_or_default()
        );
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    for note in &report.batch.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn parse_archives(values: &[String]) -> Result<BTreeMap<String, PathBuf>, AppError>
{
    let mut archives = BTreeMap::new();
    for value in values
    {
        let (mod_id, path) = value
            .split_once('=')
            .ok_or_else(|| usage_error("--archive needs MOD-ID=PATH"))?;
        // Keyed like the plan's items: by the mod's normalised id.
        archives.insert(safe_name(mod_id.trim()), PathBuf::from(path));
    }
    return Ok(archives);
}

/// A text progress printer: one line per stage change and per 10% of a
/// download. JSON output stays clean.
fn update_progress_printer(json: bool) -> impl Fn(UpdateApplyProgress)
{
    // the counter is only touched inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_decile = std::cell::Cell::new(u64::MAX);
    // the string is only borrowed inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_stage = std::cell::RefCell::new(String::new());
    return move |progress: UpdateApplyProgress| {
        if json
        {
            return;
        }
        if let Some(total) = progress.total
        {
            let percent = progress
                .received
                .saturating_mul(PROGRESS_PERCENT)
                .checked_div(total)
                .unwrap_or(PROGRESS_PERCENT);
            if percent / PROGRESS_DECILE != last_decile.get() / PROGRESS_DECILE
            {
                last_decile.set(percent);
                last_stage.borrow_mut().clone_from(&progress.stage);
                println!("progress: {} ({}%)", progress.stage, percent);
            }
        }
        else if *last_stage.borrow() != progress.stage
        {
            last_stage.borrow_mut().clone_from(&progress.stage);
            last_decile.set(u64::MAX);
            println!("progress: {}", progress.stage);
        }
    };
}

fn print_update_plan_text(plan: &UpdatePlan)
{
    println!("plan: {} (profile {})", plan.plan_id, plan.profile);
    if plan.items.is_empty()
    {
        println!("  no confirmed updates are available");
    }
    for item in &plan.items
    {
        println!(
            "  {}  {} -> {}{}  ({})",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            if item.is_dependency
            {
                "  [dependency]"
            }
            else
            {
                ""
            },
            item.source_kind
        );
        if let Some(page) = &item.page_url
        {
            println!("    page: {page}");
        }
        if let Some(size) = item.download.size
        {
            println!("    size: {}", human_bytes(size));
        }
        if let Some(compatibility) = &item.compatibility
        {
            println!("    compatibility: {compatibility}");
        }
    }
    for skipped in &plan.skipped
    {
        println!("  skipped: {skipped}");
    }
    for note in &plan.notes
    {
        println!("  note: {note}");
    }
}

fn handle_update_apply_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut plan_id: Option<String> = None;
    let mut operation_id: Option<String> = None;
    let mut archive_values: Vec<String> = Vec::new();
    let mut yes = false;
    let mut redeploy = true;
    let mut stop_on_error = crate::settings::is_update_stop_on_error();
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--archive" => {
                if let Some(value) = iter.next()
                {
                    archive_values.push(value);
                }
            }
            "--yes" => yes = true,
            "--operation" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--operation requires an operation id"));
                };
                operation_id = Some(value);
            }
            "--no-redeploy" => redeploy = false,
            "--stop-on-error" => stop_on_error = true,
            "--continue-on-error" => stop_on_error = false,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if plan_id.is_some()
                {
                    return Err(usage_error("update apply takes exactly one plan id"));
                }
                plan_id = Some(other.to_string());
            }
        }
    }
    let plan_id = plan_id.ok_or_else(|| usage_error("update apply needs a plan id"))?;
    if !yes
    {
        return Err(usage_error(
            "update apply changes imported mods; re-run with --yes",
        ));
    }
    let archives = parse_archives(&archive_values)?;
    if let Some(operation_id) = &operation_id
    {
        require_authorized_update(&game_root, operation_id, &plan_id)?;
        begin_operation_execution(&game_root, operation_id)?;
    }
    crate::reporting::set_quiet(json);
    let printer = update_progress_printer(json);
    let result = apply_update_plan(UpdateApplyRequest {
        game_root: &game_root,
        plan_id: &plan_id,
        archives: &archives,
        redeploy,
        stop_on_error,
        progress: Some(&printer),
    });
    let report = match result
    {
        Ok(report) => report,
        Err(err) =>
        {
            if let Some(operation_id) = &operation_id
            {
                let _ = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("execution failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "execution did not complete, so no postcondition could be verified"
                        .to_string(),
            evidence: vec![format!("{err}")],
        },
        );
            }
            return Err(err);
        }
    };
    if let Some(operation_id) = &operation_id
    {
        let failed = report.batch.status != "applied";
        let evidence = report
            .batch
            .items
            .iter()
            .map(|item| format!("{}: {}", item.mod_id, item.status))
            .collect::<Vec<_>>();
        if let Err(err) = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed,
            summary: format!(
                "batch {} completed with status {}",
                report.batch.batch_id, report.batch.status
            ),
            evidence,
        },
        )
        {
            log_warn!("could not record operation execution: {err}");
        }
        // Verification re-reads the durable batch instead of trusting the
        // in-memory report that produced it.
        let reread = list_update_batches(&game_root)
            .ok()
            .and_then(|batches| {
                batches
                    .into_iter()
                    .find(|batch| batch.batch_id == report.batch.batch_id)
            });
        let (verified, summary, evidence) = match reread
        {
            Some(batch) =>
            {
                let verified = batch.status == "applied";
                (
                    verified,
                    format!("re-read batch status {}", batch.status),
                    batch
                        .items
                        .iter()
                        .map(|item| format!("{}: {}", item.mod_id, item.status))
                        .collect(),
                )
            }
            None =>
            {
                (
                    false,
                    "batch could not be re-read after execution".to_string(),
                    Vec::new(),
                )
            }
        };
        if let Err(err) = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified,
            summary,
            evidence,
        },
        )
        {
            log_warn!("could not record operation verification: {err}");
        }
    }
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("batch: {}  status: {}", report.batch.batch_id, report.batch.status);
    for item in &report.batch.items
    {
        println!(
            "  {}  {} -> {}  {}{}",
            item.mod_id,
            item.from_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.to_version,
            item.status,
            item.error
                .as_ref()
                .map(|error| format!("  ({error})"))
                .unwrap_or_default()
        );
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    for note in &report.batch.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn handle_update_rollback_batch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut batch_id: Option<String> = None;
    let mut operation_id: Option<String> = None;
    let mut yes = false;
    let mut redeploy = true;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--yes" => yes = true,
            "--operation" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--operation requires an operation id"));
                };
                operation_id = Some(value);
            }
            "--no-redeploy" => redeploy = false,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if batch_id.is_some()
                {
                    return Err(usage_error("update rollback-batch takes one batch id"));
                }
                batch_id = Some(other.to_string());
            }
        }
    }
    let batch_id = batch_id.ok_or_else(|| usage_error("update rollback-batch needs a batch id"))?;
    if !yes
    {
        return Err(usage_error(
            "update rollback-batch restores imported mods; re-run with --yes",
        ));
    }
    crate::reporting::set_quiet(json);
    if let Some(operation_id) = &operation_id
    {
        require_authorized_rollback(&game_root, operation_id, &batch_id)?;
        begin_operation_execution(&game_root, operation_id)?;
    }
    let result = rollback_update_batch(
        &game_root,
        &batch_id,
        if redeploy
        {
            Redeployment::Redeploy
        }
        else
        {
            Redeployment::Skip
        },
    );
    let report = match result
    {
        Ok(report) => report,
        Err(err) =>
        {
            if let Some(operation_id) = &operation_id
            {
                let _ = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed: true,
            summary: format!("rollback failed: {err}"),
            evidence: vec![format!("{err}")],
        },
        );
                let _ = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified: false,
            summary: "rollback did not complete, so no postcondition could be verified"
                        .to_string(),
            evidence: vec![format!("{err}")],
        },
        );
            }
            return Err(err);
        }
    };
    if let Some(operation_id) = &operation_id
    {
        let failed = report.batch.status != "rolled-back";
        let evidence = report
            .batch
            .items
            .iter()
            .map(|item| format!("{}: {}", item.mod_id, item.status))
            .collect::<Vec<_>>();
        if let Err(err) = finish_operation_execution(
        &game_root,
        operation_id,
        ExecutionRecord {
            failed,
            summary: format!(
                "batch {} completed with status {}",
                report.batch.batch_id, report.batch.status
            ),
            evidence,
        },
        )
        {
            log_warn!("could not record operation execution: {err}");
        }
        let reread = list_update_batches(&game_root)
            .ok()
            .and_then(|batches| {
                batches
                    .into_iter()
                    .find(|batch| batch.batch_id == report.batch.batch_id)
            });
        let (verified, summary, evidence) = match reread
        {
            Some(batch) =>
            {
                let verified = batch.status == "rolled-back";
                (
                    verified,
                    format!("re-read batch status {}", batch.status),
                    batch
                        .items
                        .iter()
                        .map(|item| format!("{}: {}", item.mod_id, item.status))
                        .collect(),
                )
            }
            None =>
            {
                (
                    false,
                    "batch could not be re-read after rollback".to_string(),
                    Vec::new(),
                )
            }
        };
        if let Err(err) = record_operation_verification(
        &game_root,
        operation_id,
        VerificationRecord {
            verified,
            summary,
            evidence,
        },
        )
        {
            log_warn!("could not record operation verification: {err}");
        }
    }
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("batch: {}  status: {}", report.batch.batch_id, report.batch.status);
    for item in &report.batch.items
    {
        println!("  {}  {}{}", item.mod_id, item.status, item.error
            .as_ref()
            .map(|error| format!("  ({error})"))
            .unwrap_or_default());
    }
    if let Some(root) = &report.environment_rebuilt
    {
        println!("rebuilt environment: {root}");
    }
    return Ok(());
}

fn handle_update_gc_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut keep_versions = DEFAULT_KEEP_VERSIONS;
    let mut keep_records = DEFAULT_KEEP_RECORDS;
    let mut dry_run = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--keep" => {
                keep_versions = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep needs a version count"))?
                    .parse()
                    .map_err(|err| usage_error(&format!("--keep needs a version count: {err}")))?;
            }
            "--keep-records" => {
                keep_records = iter
                    .next()
                    .ok_or_else(|| usage_error("--keep-records needs a count"))?
                    .parse()
                    .map_err(|err| usage_error(&format!("--keep-records needs a count: {err}")))?;
            }
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = prune_update_state(
        &game_root,
        keep_versions,
        keep_records,
        DryRun::from_dry_run(dry_run),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "{} capture(s) of {} version(s) pruned",
        report.removed.versions,
        keep_versions
    );
    println!(
        "plans removed: {}  batches removed: {}  downloads removed: {}",
        report.removed.plans, report.removed.batches, report.removed.downloads
    );
    println!("bytes freed: {}", human_bytes(report.bytes_freed));
    if report.dry_run
    {
        println!("dry run: nothing moved");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

/// Launch the active profile through the deployment mode it declares. The
/// Steam shim calls this with `--game`; a native profile materializes and rolls
/// back, an environment uses the managed save session, and a VFS profile uses
/// the provider. The child is a fresh manager process so locking, outcomes and
/// exit codes remain identical to a direct CLI launch.
fn handle_launch_active_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut dry_run = false;
    let mut json = false;
    let mut rest = Vec::new();
    for argument in arguments
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            _ => rest.push(argument),
        }
    }
    let game_root = parse_game_root_from_arguments(rest, default_game_root_path())?;
    let profile = read_active_profile(&game_root);
    let profile_path = state_directory(&game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&profile)));
    if !profile_path.is_file()
    {
        return Err(usage_error(&format!(
            "active profile `{profile}` has no profile JSON; open the manager and select a profile"
        )));
    }
    let profile_json = read_profile_json(&profile_path)?;
    let mode = profile_deployment(&profile_json);
    let executable = std::env::current_exe()?;
    let mut command = Command::new(&executable);
    let mut child_arguments: Vec<String> = Vec::new();
    match mode
    {
        DeploymentMode::Environment =>
        {
            child_arguments.push("environment".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
        DeploymentMode::Native =>
        {
            child_arguments.push("prepare-run".to_string());
            child_arguments.push(profile.clone());
            child_arguments.push("--launch".to_string());
        }
        DeploymentMode::Vfs =>
        {
            child_arguments.push("vfs".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
    }
    if matches!(mode, DeploymentMode::Environment | DeploymentMode::Vfs)
        && crate::settings::is_cloud_saves_allowed()
    {
        child_arguments.push("--allow-cloud".to_string());
    }
    child_arguments.push("--game".to_string());
    child_arguments.push(game_root.display().to_string());
    if dry_run
    {
        if json
        {
            let value = serde_json::json!({
                "profile": profile,
                "mode": mode.as_key(),
                "executable": executable.display().to_string(),
                "arguments": child_arguments,
            });
            print_json_report(&value)?;
        }
        else
        {
            println!("profile: {profile}");
            println!("mode: {}", mode.as_key());
            println!(
                "command: {} {}",
                executable.display(),
                child_arguments.join(" ")
            );
        }
        return Ok(());
    }
    // As the UI's Play does: an environment never built is built, and one the
    // profile or the game changed since is rebuilt, before it launches.
    if matches!(mode, DeploymentMode::Environment)
        && let Some(report) = prepare_environment_for_launch(&game_root, &profile)?
    {
        println!(
            "built environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        );
    }
    command.args(&child_arguments);
    let status = command
        .status()
        .with_context(|| format!("launch active profile `{profile}`"))?;
    std::process::exit(status.code().unwrap_or(1));
}

/// The parsed state an environment command's positional argument updates.
struct EnvironmentPositional<'a>
{
    subcommand: &'a str,
    profile: &'a mut Option<String>,
    mode: &'a mut Option<String>,
}

fn handle_environment_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| {
            usage_error("environment needs build, status, verify, launch, rebuild, refresh or delete")
        })?;
    let mut profile: Option<String> = None;
    let mut mode_value: Option<String> = None;
    let mut json = false;
    let mut wait = true;
    let mut yes = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut explicit_save_set: Option<String> = None;
    let mut new_save_set: Option<String> = None;
    let mut from_live = false;
    let mut from_empty = false;
    let mut from_set: Option<String> = None;
    let mut save_revision: Option<String> = None;
    let mut shared = false;
    let mut copy_mode = false;
    let mut clone_mode = false;
    let mut hardlink_mode = false;
    let mut hash_links = false;
    let mut force = false;
    let mut expect_recipe: Option<String> = None;
    let mut save_roots: Vec<PathBuf> = Vec::new();
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--recipe" => {
                expect_recipe = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--recipe requires a digest"))?,
                );
            }
            "--no-wait" => wait = false,
            "--yes" => yes = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--copy" => copy_mode = true,
            "--clone" => clone_mode = true,
            "--hardlink" => hardlink_mode = true,
            "--hash-links" => hash_links = true,
            "--force" => force = true,
            "--save-set" =>
            {
                explicit_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            "--new-save-set" =>
            {
                new_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--new-save-set requires a name"))?,
                );
            }
            "--from-live" => from_live = true,
            "--from-empty" => from_empty = true,
            "--from-set" =>
            {
                from_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from-set requires a set name"))?,
                );
            }
            "--revision" =>
            {
                save_revision = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--revision requires an id"))?,
                );
            }
            "--shared" => shared = true,
            "--save-root" =>
            {
                save_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-root requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                accept_environment_positional(
                    other,
                    EnvironmentPositional {
                        subcommand: &subcommand,
                        profile: &mut profile,
                        mode: &mut mode_value,
                    },
                )?;
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("environment needs a profile name"))?;
    let context = EnvironmentCommandContext {
        game_root: &game_root,
        profile: &profile,
        subcommand: &subcommand,
        json,
    };
    return match subcommand.as_str()
    {
        "mode" => environment_mode_command(context, mode_value),
        "delete" =>
        {
            return delete_environment_command(
                &game_root,
                &profile,
                OutputMode::from_json(json),
                Confirmation::from_yes(yes),
            );
        }
        "launch" =>
        {
            return launch_environment_command(EnvironmentLaunchOptions {
                game_root: &game_root,
                profile: &profile,
                json,
                shared,
                wait,
                save: EnvironmentLaunchSaveSet {
                    explicit: explicit_save_set,
                    new: new_save_set,
                    revision: save_revision,
                    roots: &save_roots,
                },
                from_live,
                from_empty,
                from_set,
                accept_live,
                allow_cloud,
            });
        }
        "build" | "rebuild" =>
        {
            return environment_build_command(
                context,
                EnvironmentBuildModes {
                    copy_mode,
                    clone_mode,
                    hardlink_mode,
                    hash_links,
                    force: ForceMode::from_force(force),
                },
            );
        }
        "status" => return environment_status_command(context),
        "verify" => return environment_verify_command(context, expect_recipe),
        "refresh" => return environment_refresh_command(context),
        other => Err(usage_error(&format!(
            "unknown environment subcommand `{other}`; expected build, status, verify, launch, rebuild, refresh or delete"
        ))),
    };
}

/// Accept a positional argument for `environment`/`environment mode`.
fn accept_environment_positional(
    value: &str,
    state: EnvironmentPositional<'_>,
) -> Result<(), AppError>
{
    let EnvironmentPositional {
        subcommand,
        profile,
        mode,
    } = state;
    if subcommand == "mode" && profile.is_some()
    {
        if mode.is_some()
        {
            return Err(usage_error(
                "environment mode takes native, environment or vfs",
            ));
        }
        *mode = Some(value.to_string());
        return Ok(());
    }
    if profile.is_some()
    {
        return Err(usage_error("environment takes exactly one profile"));
    }
    *profile = Some(value.to_string());
    return Ok(());
}

/// The fields every `environment` subcommand needs after argument parsing.
struct EnvironmentCommandContext<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    subcommand: &'a str,
    json: bool,
}

fn environment_mode_command(
    context: EnvironmentCommandContext<'_>,
    mode_value: Option<String>,
) -> Result<(), AppError>
{
    let path = state_directory(context.game_root)
        .join("profiles")
        .join(format!("{}.json", context.profile));
    let profile_json = read_profile_json(&path)?;
    let mut mode = profile_deployment(&profile_json);
    if let Some(requested) = mode_value
    {
        mode = DeploymentMode::from_key(&requested)
            .ok_or_else(|| usage_error("environment mode must be native, environment or vfs"))?;
        set_profile_deployment(context.game_root, context.profile, mode)?;
    }
    if context.json
    {
        let value = serde_json::json!({
            "profile": context.profile,
            "deployment": mode.as_key(),
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("{}: deployment mode {}", context.profile, mode.as_key());
    return Ok(());
}

/// The isolation flags one environment build selected.
#[derive(Clone, Copy)]
struct EnvironmentBuildModes
{
    copy_mode: bool,
    clone_mode: bool,
    hardlink_mode: bool,
    hash_links: bool,
    /// Override the profile's preflight blockers, as `prepare-run --force` does.
    force: ForceMode,
}

fn environment_build_command(
    context: EnvironmentCommandContext<'_>,
    modes: EnvironmentBuildModes,
) -> Result<(), AppError>
{
    let selected = u8::from(modes.copy_mode) + u8::from(modes.clone_mode) + u8::from(modes.hardlink_mode);
    if selected > 1
    {
        return Err(usage_error(
            "--copy, --clone and --hardlink are mutually exclusive",
        ));
    }
    // Default and --clone are isolated: block-clone large assets where
    // supported, copy the rest. --copy forces a pure copy; --hardlink opts
    // into shared storage (not a write barrier).
    let options = CowBuildOptions {
        hardlink: modes.hardlink_mode,
        hash_links: modes.hash_links,
        clone: !modes.copy_mode && !modes.hardlink_mode,
        force: modes.force,
    };
    let report = if context.subcommand == "rebuild"
    {
        rebuild_environment_with_options(context.game_root, context.profile, options)?
    }
    else
    {
        build_environment_with_options(context.game_root, context.profile, options)?
    };
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("profile: {}", report.profile);
    println!(
        "base files: {} ({} linked, {} copied)",
        report.stats.base.files, report.stats.base.linked, report.stats.base.copied
    );
    println!("write isolation: {}", report.stats.base.linked == 0);
    println!("overlay files: {}", report.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(report.stats.copied_bytes));
    println!("recipe: {}", report.recipe_sha256);
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    println!("manifest: {}", report.manifest_path);
    return Ok(());
}

fn environment_status_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let status = environment_status(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("environment: {}", status.environment_root);
    println!("built: {}", status.built);
    println!("stale: {}", status.stale);
    println!("game version changed: {}", status.game_version_changed);
    let Some(manifest) = &status.manifest
    else
    {
        return Ok(());
    };
    println!(
        "base files: {} ({} linked, {} copied)",
        manifest.stats.base.files, manifest.stats.base.linked, manifest.stats.base.copied
    );
    println!("overlay files: {}", manifest.stats.overlay_files);
    println!("copied bytes: {}", human_bytes(manifest.stats.copied_bytes));
    if !manifest.recipe_sha256.is_empty()
    {
        println!("recipe: {}", manifest.recipe_sha256);
    }
    return Ok(());
}

fn environment_verify_command(
    context: EnvironmentCommandContext<'_>,
    expect_recipe: Option<String>,
) -> Result<(), AppError>
{
    let report = verify_environment(context.game_root, context.profile)?;
    if let Some(expected) = expect_recipe.as_deref()
    {
        let normalized = |digest: &str| {
            digest
                .trim()
                .trim_start_matches("sha256:")
                .to_ascii_lowercase()
        };
        if report.recipe_sha256.is_empty()
        {
            return Err(usage_error(
                "the environment manifest has no recipe digest; rebuild it first",
            ));
        }
        if normalized(expected) != normalized(&report.recipe_sha256)
        {
            return Err(AppError::Tool(format!(
                "environment recipe mismatch: expected {expected}, found {}",
                report.recipe_sha256
            )));
        }
    }
    if context.json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("ok: {}", report.ok);
    if !report.recipe_sha256.is_empty()
    {
        println!("recipe: {}", report.recipe_sha256);
    }
    if let Some(version) = report.game_version.as_deref()
    {
        println!("game version: {version}");
    }
    for path in &report.missing
    {
        println!("missing: {path}");
    }
    for path in &report.changed
    {
        println!("changed: {path}");
    }
    for path in &report.unexpected
    {
        println!("unexpected: {path}");
    }
    for path in &report.unsafe_unexpected
    {
        println!("unsafe unexpected: {path}");
    }
    for note in &report.notes
    {
        println!("note: {note}");
    }
    return Ok(());
}

fn environment_refresh_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let refreshed = refresh_environment_modloader(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&refreshed)?;
        return Ok(());
    }
    println!("environment {}: refreshed ModLoader profile", context.profile);
    println!("{} ({})", refreshed.entry.path, human_bytes(refreshed.entry.bytes));
    match &refreshed.rebuild_reason
    {
        Some(reason) => println!("rebuild needed: {reason}"),
        None => println!("the environment matches the profile"),
    }
    return Ok(());
}

/// The save-set side of an environment launch, kept together.
struct EnvironmentLaunchSaveSet<'a>
{
    explicit: Option<String>,
    new: Option<String>,
    revision: Option<String>,
    roots: &'a [PathBuf],
}

/// The launch flags `environment launch` parsed.
struct EnvironmentLaunchOptions<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    json: bool,
    shared: bool,
    wait: bool,
    save: EnvironmentLaunchSaveSet<'a>,
    from_live: bool,
    from_empty: bool,
    from_set: Option<String>,

    accept_live: bool,
    allow_cloud: bool,
}

/// The save-set decision a launch made before starting.
struct LaunchSaveSet
{
    selected: Option<String>,
    created_vault: Option<String>,
    unmanaged_note: Option<String>,
}

fn launch_environment_command(options: EnvironmentLaunchOptions<'_>) -> Result<(), AppError>
{
    validate_environment_launch_flags(&options)?;
    let profile_path = state_directory(options.game_root)
        .join("profiles")
        .join(format!("{}.json", options.profile));
    let profile_json = read_profile_json(&profile_path)?;
    let bound = profile_save_set(&profile_json);
    validate_managed_launch_requirement(&options, bound.as_deref())?;
    let resolved = resolve_launch_save_set(&options, bound)?;
    if let Some(set) = resolved.selected
    {
        return run_managed_environment_launch(&options, &set, resolved.created_vault.as_deref());
    }
    if let Some(note) = resolved.unmanaged_note
        && !options.json
    {
        println!("note: {note}");
    }
    let report = launch_environment(
        options.game_root,
        options.profile,
        if options.wait
        {
            LaunchWait::Wait
        }
        else
        {
            LaunchWait::Detach
        },
    )?;
    return print_unmanaged_launch(&options, &report);
}

fn validate_environment_launch_flags(
    options: &EnvironmentLaunchOptions<'_>,
) -> Result<(), AppError>
{
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.shared && (options.save.explicit.is_some() || options.save.new.is_some())
    {
        return Err(usage_error(
            "--shared cannot be combined with --save-set or --new-save-set",
        ));
    }
    if options.save.explicit.is_some() && options.save.new.is_some()
    {
        return Err(usage_error(
            "--save-set and --new-save-set are mutually exclusive",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if (options.from_live || options.from_empty || options.from_set.is_some())
        && options.save.new.is_none()
    {
        return Err(usage_error(
            "--from-live, --from-empty and --from-set require --new-save-set",
        ));
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.from_live && (options.from_empty || options.from_set.is_some())
    {
        return Err(usage_error(
            "--from-live cannot be combined with --from-empty or --from-set",
        ));
    }
    if options.from_empty && options.from_set.is_some()
    {
        return Err(usage_error(
            "--from-empty and --from-set are mutually exclusive",
        ));
    }
    if options.save.revision.is_some() && options.from_set.is_none()
    {
        return Err(usage_error("--revision requires --from-set"));
    }
    return Ok(());
}

fn validate_managed_launch_requirement(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<&str>,
) -> Result<(), AppError>
{
    if options.shared || options.wait
    {
        return Ok(());
    }
    let default_vault = options.save.new.is_none()
        && options.save.explicit.is_none()
        && bound.is_none();
    let roots_resolve = default_vault
        && save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
            .is_ok();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if options.save.new.is_some()
        || options.save.explicit.is_some()
        || bound.is_some()
        || roots_resolve
    {
        return Err(usage_error(
            "managed save sessions need to observe the game exit; re-run without \
             --no-wait, or pass --shared for an unmanaged launch",
        ));
    }
    return Ok(());
}

fn resolve_launch_save_set(
    options: &EnvironmentLaunchOptions<'_>,
    bound: Option<String>,
) -> Result<LaunchSaveSet, AppError>
{
    let mut created_vault = None;
    let mut unmanaged_note = None;
    let selected = if options.shared
    {
        None
    }
    else if let Some(name) = options.save.new.as_deref()
    {
        create_launch_save_vault(options, name)?;
        set_profile_save_set(options.game_root, options.profile, Some(name))?;
        Some(name.to_string())
    }
    else if let Some(name) = options.save.explicit.as_deref()
    {
        if !is_save_set_present(options.game_root, name)
        {
            return Err(usage_error(&format!(
                "save set `{name}` does not exist; create it with `saves set create` or pass --new-save-set"
            )));
        }
        Some(name.to_string())
    }
    else if let Some(bound) = bound
    {
        Some(bound)
    }
    else if let Ok((roots, _adapter, _profile_name)) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)
    {
        let sources = save_root_sources(&roots);
        let (name, created) = ensure_environment_vault(options.game_root, options.profile, &sources)?;
        if created
        {
            created_vault = Some(name.clone());
        }
        Some(name)
    }
    else
    {
        unmanaged_note = Some(
            "no save root resolved, so this launch runs without a managed save session".to_string(),
        );
        None
    };
    return Ok(LaunchSaveSet {
        selected,
        created_vault,
        unmanaged_note,
    });
}

fn create_launch_save_vault(
    options: &EnvironmentLaunchOptions<'_>,
    name: &str,
) -> Result<(), AppError>
{
    if let Some(set) = options.from_set.as_deref()
    {
        create_save_set(
            options.game_root,
            name,
            None,
            NewSaveSetSource::FromSet {
                set,
                revision: options.save.revision.clone(),
            },
        )?;
        return Ok(());
    }
    let (roots, _adapter, _profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    let source = if options.from_empty
    {
        NewSaveSetSource::Empty(&sources)
    }
    else
    {
        NewSaveSetSource::Live(&sources)
    };
    create_save_set(options.game_root, name, None, source)?;
    return Ok(());
}

fn run_managed_environment_launch(
    options: &EnvironmentLaunchOptions<'_>,
    set: &str,
    created_vault: Option<&str>,
) -> Result<(), AppError>
{
    let (roots, adapter, profile_name) =
        save_roots_for_command(options.game_root, Some(options.profile), options.save.roots)?;
    let sources = save_root_sources(&roots);
    if let Some(name) = created_vault
        && !options.json
    {
        println!("created and bound default save vault {name} from the live saves");
    }
    // Compatibility warnings are recorded in the session too; show them before
    // the game starts.
    let warnings = preflight_save_session(SessionPreflight {
        game_root: options.game_root,
        save_set: set,
        revision: None,
        roots: &sources,
        profile: Some(options.profile),
    })
    .map(|preflight| preflight.warnings)
    .unwrap_or_default();
    if !options.json
    {
        for warning in &warnings
        {
            println!("warning: {warning}");
        }
    }
    let outcome = run_managed_save_session(
        BeginSaveSession {
            game_root: options.game_root,
            save_set: set,
            revision: None,
            profile: &profile_name,
            adapter: adapter.as_deref(),
            backend: "environment",
            roots: &sources,
            accept_external: options.accept_live,
            allow_cloud: options.allow_cloud,
        },
        |session_id| {
            let report = launch_environment_with_pid_hook(
                options.game_root,
                options.profile,
                LaunchWait::Wait,
                |pid| record_session_game_pid(options.game_root, session_id, pid),
            )?;
            record_session_game_exit(options.game_root, session_id, report.exit_code.map(i64::from));
            Ok(report)
        },
    )?;
    let (report, ended) = match (outcome.run, outcome.ended)
    {
        (Ok(report), Ok(ended)) => (report, ended),
        (Ok(_), Err(err)) =>
        {
            return Err(AppError::Tool(format!(
                "the game exited but the save session could not be finalized: {err}"
            )));
        }
        (Err(err), Ok(ended)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session was captured as {} and the previous live saves restored",
                ended.captured_revision
            )));
        }
        (Err(err), Err(end_err)) =>
        {
            return Err(AppError::Tool(format!(
                "launch failed: {err}; the save session also failed to finalize: {end_err}"
            )));
        }
    };
    return print_managed_launch_report(options, &report, &ended, &warnings);
}

fn print_managed_launch_report(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
    ended: &SaveSessionEnd,
    warnings: &[String],
) -> Result<(), AppError>
{
    if options.json
    {
        let value = serde_json::json!({
            "launch": report,
            "save_set": ended.save_set,
            "captured_revision": ended.captured_revision,
            "live_restored": ended.live_restored,
            "restored_files": ended.restored_files,
            "save_diff": ended.save_diff,
            "warnings": warnings,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    println!("save set: {}", ended.save_set);
    println!("captured revision: {}", ended.captured_revision);
    if let Some(diff) = &ended.save_diff
    {
        println!(
            "save changes: +{} -{} ~{} ({} unchanged)",
            diff.added, diff.removed, diff.changed, diff.unchanged
        );
        if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
        {
            println!(
                "progress: money {} -> {}, missions {} -> {}",
                before.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                after.money.map(|money| format!("${money}")).unwrap_or_else(|| "?".to_string()),
                before.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string()),
                after.missions.map(|missions| missions.to_string()).unwrap_or_else(|| "?".to_string())
            );
        }
    }
    println!(
        "live saves: {}",
        if ended.live_restored { "restored" } else { "left materialized" }
    );
    return Ok(());
}

fn print_unmanaged_launch(
    options: &EnvironmentLaunchOptions<'_>,
    report: &CowLaunchReport,
) -> Result<(), AppError>
{
    if options.json
    {
        print_json_report(report)?;
        return Ok(());
    }
    println!("environment: {}", report.environment_root);
    println!("pid: {}", report.pid);
    if let Some(code) = report.exit_code
    {
        println!("exit code: {code}");
    }
    else
    {
        println!("detached");
    }
    return Ok(());
}
/// Whether a destructive command was explicitly confirmed with `--yes`.
#[derive(Clone, Copy)]
enum Confirmation
{
    Confirmed,
    Unconfirmed,
}

impl Confirmation
{
    fn from_yes(value: bool) -> Self
    {
        return if value { Confirmation::Confirmed } else { Confirmation::Unconfirmed };
    }

    fn is_confirmed(self) -> bool
    {
        return matches!(self, Confirmation::Confirmed);
    }
}

/// Move one environment to trash, reporting whether it existed.
fn delete_environment_command(
    game_root: &std::path::Path,
    profile: &str,
    json: OutputMode,
    confirmation: Confirmation,
) -> Result<(), AppError>
{
    if !confirmation.is_confirmed()
    {
        return Err(usage_error(
            "environment delete moves the environment to trash; re-run with --yes",
        ));
    }
    let removed = delete_environment(game_root, profile)?;
    if json.is_json()
    {
        let value = serde_json::json!({
            "profile": profile,
            "removed": removed,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!(
        "environment {}: {}",
        if removed { "moved to trash" } else { "not built" },
        profile
    );
    return Ok(());
}

/// The parsed options one VFS subcommand runs on.
struct VfsCommandOptions
{
    vfs_save_set: Option<String>,
    profile: Option<String>,
    json: bool,
    accept_live: bool,
    allow_cloud: bool,
    verify: bool,
    allow_existing_writes: bool,
    shared: bool,
    game_root: PathBuf,
    /// Override the profile's preflight blockers, as `prepare-run --force` does.
    force: ForceMode,
}

/// One `vfs status` invocation.
fn vfs_status(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;

            if profile.is_some()
            {
                return Err(usage_error("vfs status takes no profile"));
            }
            let status = vfs_provider_status();
            if json
            {
                print_json_report(&status)?;
                return Ok(());
            }
            println!("provider: {}", status.path);
            println!("available: {}", status.available);
            println!(
                "abi: {} (expected {})",
                status
                    .abi_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "unknown".to_string()),
                status.expected_abi
            );
            println!(
                "sha256: {}",
                status.sha256.as_deref().unwrap_or("(unknown)")
            );
            println!(
                "capabilities: mount={} launch={} write_isolation={}",
                status.mount_supported,
                status.launch_supported,
                status.write_isolation_supported
            );
            if let Some(reason) = &status.reason
            {
                println!("reason: {reason}");
            }
            println!(
                "the provider is optional; native and copy-on-write deployments remain available"
            );
            return Ok(());

}

/// One `vfs launch` invocation.
fn vfs_launch(options: VfsCommandOptions) -> Result<(), AppError>
{
    let vfs_save_set = options.vfs_save_set;
    let profile = options.profile;
    let json = options.json;
    let accept_live = options.accept_live;
    let allow_cloud = options.allow_cloud;
    let verify = options.verify;
    let allow_existing_writes = options.allow_existing_writes;
    let shared = options.shared;
    let game_root = options.game_root;

            let profile_name = profile
                .ok_or_else(|| usage_error("vfs launch needs a profile"))?;
            if shared && vfs_save_set.is_some()
            {
                return Err(usage_error(
                    "--shared cannot be combined with --save-set",
                ));
            }
            let report = launch_profile_via_vfs(
                &game_root,
                &profile_name,
                VfsLaunchOptions {
                    accept_live,
                    allow_cloud,
                    verify,
                    allow_existing_writes,
                    manage_saves: !shared,
                    save_set: vfs_save_set,
                    force: options.force,
                },
            )?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!("provider: {}", report.provider);
            println!("profile: {}", report.profile);
            println!("pid: {}", report.pid);
            println!("exit code: {}", report.exit_code);
            println!(
                "mounts: {} directory, {} file overlay(s)",
                report.directory_mounts, report.file_overlays
            );
            println!("overwrite: {}", report.overwrite_root);
            println!("provider log: {}", report.provider_log);
            println!(
                "write isolation: {}",
                report.write_isolation_supported
            );
            if let Some(revision) = &report.managed_save_revision
            {
                println!(
                    "save session: captured {revision}; live restored: {}",
                    report.live_restored.unwrap_or(false)
                );
            }
            for line in &report.drift
            {
                println!("drift: {line}");
            }
            for note in &report.notes
            {
                println!("note: {note}");
            }
            return Ok(());

}

/// One `vfs probe` invocation.
fn vfs_probe(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            if profile.is_some()
            {
                return Err(usage_error("vfs probe takes no profile"));
            }
            let report = probe_vfs_provider(&game_root)?;
            if json
            {
                print_json_report(&report)?;
            }
            else
            {
                println!("provider: {}", report.provider);
                println!("mount: {}", report.mount_ok);
                println!("pid: {}", report.launch_pid);
                println!("exit code: {}", report.exit_code);
                println!("virtual read: {}", report.virtual_read_ok);
                println!("virtual read (32-bit): {}", report.virtual_read_32bit);
                println!("write isolation: {}", report.write_isolation_ok);
                println!("provider log: {}", report.provider_log);
                if let Some(detail) = &report.detail
                {
                    println!("detail: {detail}");
                }
            }
            if !report.virtual_read_ok
            {
                return Err(AppError::Tool(
                    report
                        .detail
                        .unwrap_or_else(|| "the virtual file was not visible".to_string()),
                ));
            }
            return Ok(());

}

/// One `vfs plan` invocation.
fn vfs_plan(options: VfsCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let json = options.json;
    let game_root = options.game_root;

            let profile_name = profile.unwrap_or_else(|| read_active_profile(&game_root));
            let plan = collect_vfs_mount_plan(&game_root, &profile_name)?;
            if json
            {
                print_json_report(&plan)?;
                return Ok(());
            }
            println!("profile: {}", plan.profile);
            println!(
                "mounts: {} directory, {} file",
                plan.mounts.len(),
                plan.files.len()
            );
            for mount in &plan.mounts
            {
                println!(
                    "  {} [{}]: {} -> {}",
                    mount.mod_id, mount.kind, mount.source, mount.target
                );
            }
            for file in &plan.files
            {
                println!(
                    "  {} [{} file]: {} -> {}",
                    file.mod_id, file.kind, file.source, file.target
                );
            }
            for note in &plan.notes
            {
                println!("note: {note}");
            }
            println!(
                "this is the overlay plan only; no provider mounted or launched anything"
            );
            return Ok(());

}

fn handle_vfs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("vfs needs a subcommand; try `vfs status`"))?;
    let mut json = false;
    let mut accept_live = false;
    let mut allow_cloud = false;
    let mut verify = true;
    let mut allow_existing_writes = false;
    let mut shared = false;
    let mut force = false;
    let mut vfs_save_set: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--accept-live" => accept_live = true,
            "--allow-cloud" => allow_cloud = true,
            "--no-verify" => verify = false,
            "--allow-existing-writes" => allow_existing_writes = true,
            "--shared" => shared = true,
            "--force" => force = true,
            "--save-set" =>
            {
                vfs_save_set = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--save-set requires a name"))?,
                );
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("vfs takes at most one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    return match subcommand.as_str()
    {
        "status" => vfs_status(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "launch" => vfs_launch(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "probe" => vfs_probe(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        "plan" => vfs_plan(VfsCommandOptions { vfs_save_set, profile, json, accept_live, allow_cloud, verify, allow_existing_writes, shared, game_root, force: ForceMode::from_force(force) }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown vfs subcommand `{other}`; expected status, plan, probe or launch"
            )))
        }
    };
}

fn handle_update_check_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut only: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--mod" => only = Some(iter.next().ok_or_else(|| usage_error("--mod needs a mod id"))?),
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = check_updates_matching(&game_root, only.as_deref())?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize update report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("checked: {} mod(s)", report.items.len());
    for item in &report.items
    {
        println!(
            "{:<40} {:>10} -> {:<10} {}",
            item.mod_id,
            item.current_version
                .clone()
                .unwrap_or_else(|| "(unknown)".to_string()),
            item.latest_version,
            item.status
        );
    }
    for skipped in &report.skipped
    {
        println!("skipped: {skipped}");
    }
    for error in &report.errors
    {
        println!("error: {error}");
    }
    return Ok(());
}

/// `mod version <id> [--set VERSION] [--scheme ...]`: show or set the release
/// version the update checker compares against.
fn handle_mod_version_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut set: Option<String> = None;
    let mut scheme: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--set" => set = iter.next(),
            "--scheme" => scheme = iter.next(),
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod version takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod version needs a mod id"))?;
    if set.is_some() || scheme.is_some()
    {
        let path = set_mod_release_version(&game_root, &id, set.as_deref(), scheme.as_deref())?;
        println!("mod json: {}", path.display());
        return Ok(());
    }
    let path = state_directory(&game_root)
        .join("mods")
        .join(safe_name(&id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    if json
    {
        let value = serde_json::json!({
            "id": config.id,
            "release_version": config.release_version,
            "version_scheme": config.version_scheme,
            "update_source": config.update_source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize mod version: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("mod: {}", config.id);
    println!(
        "release version: {}",
        config
            .release_version
            .unwrap_or_else(|| "(unknown)".to_string())
    );
    println!(
        "version scheme : {}",
        config
            .version_scheme
            .unwrap_or_else(|| "(inferred)".to_string())
    );
    if let Some(source) = config.update_source
    {
        println!(
            "update source  : {}{}",
            source.kind,
            if source.confirmed { " (confirmed)" } else { " (unconfirmed)" }
        );
        if let Some(page) = source.page_url
        {
            println!("page           : {page}");
        }
    }
    return Ok(());
}
/// CLI defaults and list bounds.
const TWO_PATHS: usize = 2;
const BITS_64: u32 = 64;
const BITS_32: u32 = 32;
const DEFAULT_HEARTBEAT_SECS: u64 = 5;
const DEFAULT_LIST_LIMIT: usize = 10;
const MAX_LIST_LIMIT: usize = 50;
const PATH_LIST_LIMIT: usize = 20;
/// Test index vocabulary.
#[cfg(test)]
const SECOND_ARGUMENT_INDEX: usize = 2;
#[cfg(test)]
const FOURTH_ARGUMENT_INDEX: usize = 4;

fn handle_compose_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut picks: Vec<ComposePick> = Vec::new();
    let mut skips: Vec<String> = Vec::new();
    let mut save_plan: Option<PathBuf> = None;
    let mut import_after = false;
    let mut dry_run = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--take" => {
                let pattern = iter
                    .next()
                    .ok_or_else(|| usage_error("--take needs a target pattern"))?;
                picks.push(ComposePick {
                    pattern,
                    family: None,
                    from: None,
                    skip: Vec::new(),
                });
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a compose plan file"))?;
                picks.extend(read_compose_plan(Path::new(&value))?);
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
            "--skip" => {
                let pattern = iter
                    .next()
                    .ok_or_else(|| usage_error("--skip needs a target pattern"))?;
                skips.push(pattern);
            }
            "--take-family" => {
                let family = iter
                    .next()
                    .ok_or_else(|| usage_error("--take-family needs a family name"))?;
                picks.push(ComposePick {
                    pattern: String::new(),
                    family: Some(family),
                    from: None,
                    skip: Vec::new(),
                });
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                let Some(last) = picks.last_mut() else {
                    return Err(usage_error("--from must follow a --take"));
                };
                last.from = Some(value);
            }
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            "--import" => import_after = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if output.is_some()
                {
                    return Err(usage_error("compose takes exactly one output folder"));
                }
                output = Some(PathBuf::from(other));
            }
        }
    }
    let Some(output) = output else {
        return Err(usage_error("compose needs an output package folder"));
    };
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let options = ComposeOptions {
        profile: profile.clone(),
        output,
        picks,
        skips,
        dry_run,
    };
    let report = compose_package(&game_root, &options)?;
    if import_after
    {
        if report.dry_run
        {
            return Err(usage_error("--import cannot be combined with --dry-run"));
        }
        import_composed_package(&game_root, &profile, &options.output)?;
    }
    if let Some(plan_path) = &save_plan
    {
        let document = compose_plan_document(&options.picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize compose plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}
"))?;
        println!("plan: {}", plan_path.display());
    }
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize compose report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "composed: {} file(s) from profile {}",
        report.files.len(),
        report.profile
    );
    for file in &report.files
    {
        println!("  {} <- {}", file.target, file.mod_id);
    }
    for unmatched in &report.unmatched
    {
        println!("unmatched: {unmatched}");
    }
    if !report.dry_run
    {
        println!("manifest: {}", report.manifest);
    }
    return Ok(());
}

struct PresetProfileMixRequest<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    target: Option<String>,
    overlay_from: Option<String>,
    only: &'a [String],
    plan: Option<&'a Path>,
    save_plan: Option<&'a Path>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_mix_profile(request: PresetProfileMixRequest<'_>) -> Result<(), AppError>
{
    let Some(target) = request.target.as_deref() else {
        return Err(usage_error("preset mix-profile needs --target <game-relative path>"));
    };
    let inline_selection = request.overlay_from.is_some() || !request.only.is_empty();
    if request.plan.is_some() && inline_selection
    {
        return Err(usage_error(
            "--plan cannot be combined with --from or --only; put the selection in the plan",
        ));
    }
    if let Some(plan_path) = request.plan
    {
        let picks = read_preset_mix_plan(plan_path)?;
        let report = mix_profile_preset_plan(MixProfilePresetPlanRequest {
            game_root: request.game_root,
            profile: request.profile,
            target,
            picks: &picks,
            dry_run: request.dry_run,
        })?;
        if let Some(saved) = request.save_plan
        {
            write_profile_mix_plan(saved, &picks)?;
        }
        return report_preset_profile_mix_plan(&request, &report);
    }
    let target = target.to_string();
    let report = mix_profile_preset(MixProfilePresetRequest {
        game_root: request.game_root,
        profile: request.profile,
        target: &target,
        overlay_mod: request.overlay_from.as_deref(),
        selectors: request.only,
        dry_run: request.dry_run,
    })?;
    if let Some(saved) = request.save_plan
    {
        let picks = vec![PresetMixPlanPick {
            from: report.overlay_mod.clone(),
            only: request.only.to_vec(),
        }];
        write_profile_mix_plan(saved, &picks)?;
    }
    if request.json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize preset mix report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "target: {} (winner {})",
        report.target, report.base_mod
    );
    println!("overlay: {}", report.overlay_mod);
    println!("operations: {}", report.operations);
    for key in &report.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &report.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if report.applied
    {
        println!("patches written to profile {}", report.profile);
    }
    else
    {
        println!("dry run: no patches written");
    }
    return Ok(());
}

fn write_profile_mix_plan(path: &Path, picks: &[PresetMixPlanPick]) -> Result<(), AppError>
{
    let document = preset_mix_plan_document(picks);
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
    write_text_atomic(path, &format!("{text}\n"))?;
    println!("plan: {}", path.display());
    return Ok(());
}

fn report_preset_profile_mix_plan(
    request: &PresetProfileMixRequest<'_>,
    report: &PresetProfileMixPlan,
) -> Result<(), AppError>
{
    if request.json
    {
        let text = serde_json::to_string_pretty(report)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "target: {} (winner {})",
        report.target, report.base_mod
    );
    for (index, pick) in report.picks.iter().enumerate()
    {
        println!(
            "pick {}: {} operations: {}",
            index + 1,
            pick.overlay_mod,
            pick.operations
        );
        for key in &pick.unmatched_keys
        {
            println!("  unmatched key: {key}");
        }
        for selector in &pick.unmatched_selectors
        {
            println!("  selector matched nothing: {selector}");
        }
    }
    println!("operations: {}", report.operations);
    if report.applied
    {
        println!("patches written to profile {}", report.profile);
    }
    else
    {
        println!("dry run: no patches written");
    }
    return Ok(());
}

struct PresetProfileRequest<'a>
{
    game_root: &'a Path,
    profile: &'a str,
    target: Option<String>,
    overlay_from: Option<String>,
    json: bool,
}

fn handle_preset_diff_profile(request: PresetProfileRequest<'_>) -> Result<(), AppError>
{
    let Some(target) = request.target else {
        return Err(usage_error("preset diff-profile needs --target <game-relative path>"));
    };
    let report = diff_profile_preset(PresetProfileDiffRequest {
        game_root: request.game_root,
        profile: request.profile,
        target: &target,
        overlay_mod: request.overlay_from.as_deref(),
    })?;
    if request.json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "target: {} (winner {})",
        report.target, report.base_mod
    );
    println!("overlay: {}", report.overlay_mod);
    if report.differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&report.differences);
    return Ok(());
}

fn handle_assets_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut family: Option<String> = None;
    let mut pattern: Option<String> = None;
    let mut from_mod: Option<String> = None;
    let mut external = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--external" => external = true,
            "--family" => {
                family = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--family needs a name"))?,
                );
            }
            "--match" => {
                pattern = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--match needs a pattern"))?,
                );
            }
            "--from" => {
                from_mod = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from needs a mod id"))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("assets takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if external
    {
        // Files external-tool steps declare they write (OpenIV manifests), even
        // when only one mod writes one: the inventory asset picking misses when
        // content lives inside archives.
        let mut report = collect_manual_step_inventory(&game_root, &profile)?;
        if let Some(pattern) = pattern.as_deref()
        {
            report
                .targets
                .retain(|target| is_winner_pattern_match(pattern, &target.target));
        }
        if let Some(from_mod) = from_mod.as_deref()
        {
            report.targets.retain(|target| {
                target
                    .providers
                    .iter()
                    .any(|provider| provider.eq_ignore_ascii_case(from_mod))
            });
        }
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize external targets: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        println!(
            "{} external-tool target(s) in profile {profile}",
            report.targets.len()
        );
        for target in report.targets.iter().take(ASSETS_SAMPLE)
        {
            println!("  {} [{}]", target.target, target.providers.join(", "));
        }
        if report.targets.len() > ASSETS_SAMPLE
        {
            println!(
                "  … and {} more",
                report.targets.len() - ASSETS_SAMPLE
            );
        }
        for manifest in &report.unreadable
        {
            println!("  unreadable manifest: {manifest}");
        }
        return Ok(());
    }
    let assets = list_profile_assets(
        &game_root,
        &profile,
        AssetFilter {
            family: family.as_deref(),
            pattern: pattern.as_deref(),
            from_mod: from_mod.as_deref(),
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&assets)
            .map_err(|err| AppError::Tool(format!("serialize assets: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} asset(s) in profile {profile}", assets.len());
    for asset in assets.iter().take(ASSETS_SAMPLE)
    {
        println!("  {} [{}]", asset.target, asset.providers.join(", "));
    }
    if assets.len() > ASSETS_SAMPLE
    {
        println!("  … and {} more", assets.len() - ASSETS_SAMPLE);
    }
    return Ok(());
}

fn handle_configs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut pattern: Option<String> = None;
    let mut from_mod: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--match" => {
                pattern = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--match needs a pattern"))?,
                );
            }
            "--from" => {
                from_mod = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--from needs a mod id"))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("configs takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let configs = list_profile_configs(
        &game_root,
        &profile,
        ConfigFilter {
            pattern: pattern.as_deref(),
            from_mod: from_mod.as_deref(),
        },
    )?;
    if json
    {
        let text = serde_json::to_string_pretty(&configs)
            .map_err(|err| AppError::Tool(format!("serialize configs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{} config(s) in profile {profile}", configs.len());
    for config in configs.iter().take(ASSETS_SAMPLE)
    {
        println!(
            "  {} [{}] {} setting(s)",
            config.target,
            config.providers.join(", "),
            config.settings
        );
    }
    if configs.len() > ASSETS_SAMPLE
    {
        println!("  … and {} more", configs.len() - ASSETS_SAMPLE);
    }
    return Ok(());
}

/// How many assets the text listing shows before summarizing.
const ASSETS_SAMPLE: usize = 50;

fn handle_experiment_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("results")
    {
        return handle_experiment_results_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("bundle")
    {
        return handle_experiment_bundle_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("design")
    {
        return handle_experiment_design_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("spec")
    {
        return handle_experiment_spec_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("verify")
    {
        return handle_experiment_verify_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    if arguments.first().map(String::as_str) == Some("compare")
    {
        return handle_experiment_compare_command(
            arguments.into_iter().skip(1).collect(),
        );
    }
    let mut game_root = default_game_root_path();
    let mut output: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = export_experiment(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("experiment record: {}", report.path);
    println!("digest: {}", report.record.digest);
    println!(
        "profile: {} environment: {} (built={}, stale={}, write isolated={})",
        report.record.profile,
        report.record.environment.mode,
        report.record.environment.built,
        report.record.environment.stale,
        report.record.environment.write_isolated
    );
    if let Some(set) = &report.record.save_set
    {
        println!(
            "save set: {} active {}{}{}",
            set.name,
            set.active_revision.as_deref().unwrap_or("(none)"),
            set.capture_provider
                .as_deref()
                .map(|provider| format!(" via {provider}"))
                .unwrap_or_default(),
            if set.linked_artifacts.is_empty()
            {
                String::new()
            }
            else
            {
                format!(
                    "; {} linked artifact(s): {}",
                    set.linked_artifacts.len(),
                    set.linked_artifacts
                        .iter()
                        .map(|artifact| artifact.provider.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        );
    }
    println!("mods: {}", report.record.mods.len());
    return Ok(());
}

fn handle_experiment_results_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut file: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--file" =>
            {
                file = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--file needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment results takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let Some(file) = file
    else
    {
        let results = read_experiment_results(&game_root, &profile)?;
        if json
        {
            print_json_report(&serde_json::json!({
                "profile": profile,
                "results": results,
            }))?;
            return Ok(());
        }
        match results
        {
            Some(results) =>
            {
                println!(
                    "experiment results for {profile}: {}\n",
                    serde_json::to_string_pretty(&results)
                        .unwrap_or_else(|_| "(unreadable)".to_string())
                );
            }
            None =>
            {
                println!(
                    "no experiment results for {profile}; pass --file <results.json> to record observations, outcome, conclusion and evidence"
                );
            }
        }
        return Ok(());
    };
    let text = read_capped(&file, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment results {}", file.display()))?;
    let results: ExperimentResults = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment results: {err}")))?;
    let path = write_experiment_results(&game_root, &profile, &results)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": profile,
            "path": path.display().to_string(),
            "results": results,
        }))?;
        return Ok(());
    }
    println!(
        "experiment results for {profile} written to {}",
        path.display()
    );
    return Ok(());
}

fn handle_experiment_bundle_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment bundle takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report =
        export_experiment_bundle(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        if !report.matches
        {
            return Err(usage_error(
                "experiment bundle was written, but the record did not verify",
            ));
        }
        return Ok(());
    }
    println!("experiment bundle: {}", report.directory);
    println!("specification: {}", report.specification);
    println!("record: {}", report.record);
    println!("manifest: {} ({})", report.manifest, report.manifest_digest);
    println!(
        "verification: {}",
        if report.matches { "matches" } else { "does not match" }
    );
    for note in &report.notes
    {
        println!("  {note}");
    }
    if !report.matches
    {
        return Err(usage_error(
            "experiment bundle was written, but the record did not verify",
        ));
    }
    return Ok(());
}

fn handle_experiment_design_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut file: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--file" =>
            {
                file = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--file needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment design takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let Some(file) = file
    else
    {
        let design = read_experiment_design(&game_root, &profile)?;
        if json
        {
            print_json_report(&serde_json::json!({
                "profile": profile,
                "design": design,
            }))?;
            return Ok(());
        }
        match design
        {
            Some(design) =>
            {
                println!(
                    "experiment design for {profile}: {}\n",
                    serde_json::to_string_pretty(&design)
                        .unwrap_or_else(|_| "(unreadable)".to_string())
                );
            }
            None =>
            {
                println!(
                    "no experiment design for {profile}; pass --file <design.json> to record the hypothesis, intervention, controls, measurements and validity criteria"
                );
            }
        }
        return Ok(());
    };
    let text = read_capped(&file, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read experiment design {}", file.display()))?;
    let design: ExperimentDesign = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid experiment design: {err}")))?;
    let path = write_experiment_design(&game_root, &profile, &design)?;
    if json
    {
        print_json_report(&serde_json::json!({
            "profile": profile,
            "path": path.display().to_string(),
            "design": design,
        }))?;
        return Ok(());
    }
    println!(
        "experiment design for {profile} written to {}",
        path.display()
    );
    return Ok(());
}

fn handle_experiment_spec_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut output: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if profile.is_some()
                {
                    return Err(usage_error("experiment spec takes one profile"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report =
        export_experiment_specification(&game_root, &profile, output.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    let specification = &report.specification;
    println!("experiment specification: {}", report.path);
    println!("digest: {}", specification.digest);
    println!(
        "profile: {} environment: {} (recipe {}, game version {})",
        specification.profile,
        specification.environment.mode,
        specification.environment.recipe_sha256.as_deref().unwrap_or("missing"),
        specification.environment.game_version.as_deref().unwrap_or("unrecorded")
    );
    println!(
        "mods: {}; save selection: {}",
        specification.mods.len(),
        specification
            .save
            .as_ref()
            .map(|save| format!(
                "{} revision {}",
                save.name,
                save.revision.as_deref().unwrap_or("(none)")
            ))
            .unwrap_or_else(|| "(none)".to_string())
    );
    return Ok(());
}

fn handle_experiment_verify_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut record: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if record.is_some()
                {
                    return Err(usage_error("experiment verify takes one record path"));
                }
                record = Some(PathBuf::from(other));
            }
        }
    }
    let record = record.ok_or_else(|| usage_error("experiment verify needs a record path"))?;
    let report = verify_experiment(&game_root, &record)?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("record: {}", report.path);
        println!("profile: {}", report.profile);
        println!("match: {}", report.matches);
        println!("expected: {}", report.expected_digest);
        println!("actual:   {}", report.actual_digest);
        for note in &report.notes
        {
            println!("  {note}");
        }
    }
    if !report.matches
    {
        return Err(AppError::Tool(format!(
            "experiment record {} does not match the current environment ({} difference(s))",
            report.path,
            report.notes.len()
        )));
    }
    return Ok(());
}

fn handle_experiment_compare_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => paths.push(PathBuf::from(other)),
        }
    }
    if paths.len() != TWO_PATHS
    {
        return Err(usage_error("experiment compare needs two record paths"));
    }
    let report = compare_experiment_files(&paths[0], &paths[1])?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("a: {}", report.a);
        println!("b: {}", report.b);
        println!("match: {}", report.matches);
        for note in &report.notes
        {
            println!("  {note}");
        }
    }
    if !report.matches
    {
        return Err(AppError::Tool(format!(
            "experiment records differ ({} difference(s))",
            report.notes.len()
        )));
    }
    return Ok(());
}

fn handle_package_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("package needs a subcommand; try `package browse`"))?;
    if subcommand != "browse"
    {
        return Err(usage_error(&format!(
            "unknown package subcommand `{subcommand}`; expected browse"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut query: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = browse_packages(&game_root, query.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "packages: {} of {} imported{}",
        report.matched,
        report.available,
        report
            .query
            .as_deref()
            .map(|query| format!(" matching `{query}`"))
            .unwrap_or_default()
    );
    for entry in &report.entries
    {
        println!(
            "  {:<28} {:<12} {}{}",
            entry.id,
            entry.release_version.as_deref().unwrap_or("-"),
            entry
                .source
                .as_ref()
                .map(|source| format!(
                    "{} {}{}",
                    source.kind,
                    if source.confirmed { "" } else { "(unconfirmed) " },
                    source.page_url.as_deref().unwrap_or("")
                ))
                .unwrap_or_else(|| "no source".to_string()),
            entry
                .update
                .as_ref()
                .map(|update| format!(
                    " — update {} ({})",
                    update.latest_version, update.status
                ))
                .unwrap_or_default()
        );
        if !entry.profiles.is_empty()
        {
            println!("    profiles: {}", entry.profiles.join(", "));
        }
    }
    return Ok(());
}

fn handle_engine_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("engine needs a subcommand; try `engine inspect`"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown engine subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let report = inspect_engine(&game_root)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "engine image: {} ({}, {} bit{})",
        report.image.path,
        report.image.machine,
        if report.image.is_64_bit { BITS_64 } else { BITS_32 },
        if report.image.large_address_aware {
            ", large-address-aware"
        } else {
            ""
        }
    );
    println!(
        "subsystem: {} {}; image base: {}; bytes: {}",
        report.image.subsystem,
        report.image.subsystem_version,
        report.image.image_base,
        report.image.bytes
    );
    if !report.renderer_files.is_empty()
    {
        println!("renderer files: {}", report.renderer_files.join(", "));
    }
    if !report.loader_files.is_empty()
    {
        println!("loader files: {}", report.loader_files.join(", "));
    }
    for note in &report.notes
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_runtime_hook_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut adapter: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut pid: Option<u32> = None;
    let mut save_roots = Vec::new();
    let mut once = false;
    let mut heartbeat_secs = DEFAULT_HEARTBEAT_SECS;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--once" => once = true,
            "--game-root" | GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            "--adapter" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--adapter requires a name"));
                };
                adapter = Some(value);
            }
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            "--pid" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--pid requires a process id"));
                };
                pid = Some(value.parse::<u32>().map_err(|err| {
                    usage_error(&format!("--pid requires an integer process id: {err}"))
                })?);
            }
            "--heartbeat-secs" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--heartbeat-secs requires a number"));
                };
                heartbeat_secs = value.parse::<u64>().map_err(|err| {
                    usage_error(&format!("--heartbeat-secs requires a positive integer: {err}"))
                })?;
            }
            "--save-root" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--save-root requires a path"));
                };
                save_roots.push(PathBuf::from(value));
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let adapter = adapter.ok_or_else(|| {
        usage_error("runtime-hook needs --adapter <name>")
    })?;
    let pid = pid.ok_or_else(|| {
        usage_error("runtime-hook needs --pid <game-process-id>")
    })?;
    if save_roots.is_empty()
    {
        return Err(usage_error(
            "runtime-hook needs at least one --save-root <path>",
        ));
    }
    println!(
        "runtime hook registered for {} (pid {pid}){}",
        adapter,
        if once { " (one poll)" } else { "" }
    );
    return run_runtime_hook(RuntimeHookConfig {
        game_root,
        adapter,
        profile,
        pid,
        save_roots,
        once,
        heartbeat_secs,
    });
}

fn handle_storefront_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("storefront needs a subcommand; try `storefront browse <dir>`"))?;
    if subcommand == "install"
    {
        return handle_storefront_install_command(iter.collect());
    }
    if subcommand == "search"
    {
        return handle_storefront_search_command(iter.collect());
    }
    if subcommand == "resolve"
    {
        return handle_storefront_resolve_command(iter.collect());
    }
    if subcommand == "fetch"
    {
        return handle_storefront_fetch_command(iter.collect());
    }
    if subcommand == "acquire"
    {
        return handle_storefront_acquire_command(iter.collect());
    }
    if subcommand == "catalog"
    {
        return handle_storefront_catalog_command(iter.collect());
    }
    if subcommand != "browse"
    {
        return Err(usage_error(&format!(
            "unknown storefront subcommand `{subcommand}`; expected browse"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut query: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if source.is_some()
                {
                    return Err(usage_error(
                        "storefront browse takes one source directory",
                    ));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront browse needs a source directory")
    })?;
    let report = browse_package_source(&game_root, &source, query.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "source: {} — {} package(s), {} installable, {} refused",
        report.source,
        report.entries.len(),
        report.installable,
        report.refused
    );
    for entry in &report.entries
    {
        println!(
            "  {:<12} {:<24} {}{}{}",
            entry.status,
            entry.package_id.as_deref().unwrap_or("-"),
            entry
                .display_name
                .as_deref()
                .map(|name| format!("{name} "))
                .unwrap_or_default(),
            entry.path,
            if entry.already_imported {
                " [imported]"
            } else {
                ""
            }
        );
        if let Some(version) = &entry.version
        {
            println!("    version: {version}");
        }
        for dependency in &entry.dependencies
        {
            println!("    dependency: {dependency}");
        }
        if let Some(error) = &entry.error
        {
            println!("    {error}");
        }
        for warning in &entry.warnings
        {
            println!("    warning: {warning}");
        }
    }
    return Ok(());
}

fn handle_storefront_acquire_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut as_id: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--asset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--asset requires a name"));
                };
                asset_name = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--as-id" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--as-id requires a mod id"));
                };
                as_id = Some(value);
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront acquire needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            acquire_github_package(GithubAcquire {
                game_root: &game_root,
                owner,
                repo,
                asset_name: asset_name.as_deref(),
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus acquire selects the main file; --asset is not used",
                ));
            }
            acquire_nexus_package(NexusAcquire {
                game_root: &game_root,
                domain: &domain,
                mod_id: id,
                output: &output,
                as_id: as_id.as_deref(),
            })?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront acquire needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} ({} bytes, {})",
        report.fetch.asset, report.fetch.bytes, report.fetch.sha256
    );
    println!("import proposal: {}", report.operation);
    println!("record: {}", report.record);
    if let Some(digest) = &report.authorization_digest
    {
        println!("authorization digest: {digest}");
    }
    println!(
        "authorize with `operation authorize {} --digest <digest>`, then `import \"{}\" --operation {}`",
        report.operation, report.fetch.output, report.operation
    );
    return Ok(());
}

fn handle_storefront_fetch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut asset_name: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--asset" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--asset requires a name"));
                };
                asset_name = Some(value);
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let output = output.ok_or_else(|| {
        usage_error("storefront fetch needs --output <file>")
    })?;
    let report = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            fetch_github_asset(owner, repo, asset_name.as_deref(), &output)?
        }
        (None, Some((domain, id))) =>
        {
            if asset_name.is_some()
            {
                return Err(usage_error(
                    "Nexus fetch selects the main file; --asset is not used",
                ));
            }
            fetch_nexus_asset(&domain, id, &output)?
        }
        _ =>
        {
            return Err(usage_error(
                "storefront fetch needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "downloaded {} from {} to {} ({} bytes, {}{})",
        report.asset,
        report.provider,
        report.output,
        report.bytes,
        report.sha256,
        report
            .verified
            .map(|verified| if verified { ", verified" } else { "" })
            .unwrap_or_default()
    );
    println!("review and import it through the normal package path");
    return Ok(());
}

fn handle_storefront_resolve_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut github: Option<String> = None;
    let mut nexus: Option<(String, u64)> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--github" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--github requires owner/repo"));
                };
                github = Some(value);
            }
            "--nexus" => nexus = Some(parse_nexus_flag(&mut iter)?),
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let resolution = match (github, nexus)
    {
        (Some(repository), None) =>
        {
            let (owner, repo) = repository.split_once('/').ok_or_else(|| {
                usage_error("--github needs owner/repo")
            })?;
            resolve_github_package(owner, repo)?
        }
        (None, Some((domain, id))) => resolve_nexus_package(&domain, id)?,
        _ =>
        {
            return Err(usage_error(
                "storefront resolve needs exactly one of --github owner/repo or --nexus domain mod-id",
            ));
        }
    };
    if json
    {
        print_json_report(&resolution)?;
        return Ok(());
    }
    println!(
        "{} {} {}",
        resolution.provider, resolution.name, resolution.version
    );
    if let Some(url) = &resolution.page_url
    {
        println!("page: {url}");
    }
    if let Some(url) = &resolution.download_url
    {
        println!("download: {url}");
    }
    println!(
        "manual handoff required: {}",
        if resolution.manual { "yes" } else { "no" }
    );
    for asset in &resolution.assets
    {
        println!(
            "  {}{}{}",
            asset.name,
            asset
                .size
                .map(|size| format!(" ({size} bytes)"))
                .unwrap_or_default(),
            asset
                .sha256
                .as_deref()
                .map(|sha| format!(" {sha}"))
                .unwrap_or_default()
        );
    }
    for note in &resolution.notes
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_storefront_catalog_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut query: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value.to_ascii_lowercase());
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
        }
    }
    let catalog = read_storefront_catalog(&game_root)?;
    let entries = catalog
        .entries
        .iter()
        .filter(|entry| {
            query.as_deref().is_none_or(|query| {
                entry.name.to_ascii_lowercase().contains(query)
                    || entry
                        .description
                        .as_deref()
                        .is_some_and(|description| {
                            description.to_ascii_lowercase().contains(query)
                        })
            })
        })
        .collect::<Vec<_>>();
    if json
    {
        print_json_report(&serde_json::json!({
            "version": catalog.version,
            "updated_unix": catalog.updated_unix,
            "entries": entries,
        }))?;
        return Ok(());
    }
    println!(
        "storefront catalog: {} of {} entr(ies)",
        entries.len(),
        catalog.entries.len()
    );
    for entry in entries
    {
        println!("  {:<8} {:<40} {}", entry.provider, entry.name, entry.url);
    }
    return Ok(());
}

fn handle_storefront_search_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut query: Option<String> = None;
    let mut limit = DEFAULT_LIST_LIMIT;
    let mut nexus_domain: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut save = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--save" => save = true,
            "--game" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            "--nexus" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--nexus requires a game domain"));
                };
                nexus_domain = Some(value);
            }
            "--limit" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--limit requires a count"));
                };
                limit = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--limit requires a positive integer: {err}")))?;
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if query.is_some()
                {
                    return Err(usage_error(
                        "storefront search takes one query",
                    ));
                }
                query = Some(other.to_string());
            }
        }
    }
    let query = query.ok_or_else(|| usage_error("storefront search needs a query"))?;
    let entries = if let Some(domain) = nexus_domain.as_deref()
    {
        search_nexus_packages(domain, &query, limit)?
    }
    else
    {
        search_github_packages(&query, limit)?
    };
    if save
    {
        save_external_catalog(&game_root, &entries)?;
    }
    if json
    {
        print_json_report(&serde_json::json!({
            "query": query,
            "provider": nexus_domain.as_deref().map(|domain| format!("nexus:{domain}")).unwrap_or_else(|| "github".to_string()),
            "entries": entries,
        }))?;
        return Ok(());
    }
    println!(
        "{} results for `{query}`: {} (external candidates; not verified installable)",
        nexus_domain.as_deref().map(|domain| format!("nexus:{domain}")).unwrap_or_else(|| "github".to_string()),
        entries.len()
    );
    for entry in &entries
    {
        println!(
            "  {:<40} {}",
            entry.name, entry.url
        );
        if let Some(description) = &entry.description
        {
            println!("    {description}");
        }
        if let Some(version) = &entry.version
        {
            println!("    version: {version}");
        }
        if let Some(author) = &entry.author
        {
            println!("    author: {author}");
        }
        if entry.downloads > 0
        {
            println!("    downloads: {}", entry.downloads);
        }
        if entry.stars > 0
        {
            println!("    stars: {}", entry.stars);
        }
        if let Some(license) = &entry.license
        {
            println!("    license: {license}");
        }
    }
    if save
    {
        println!("saved to the storefront catalog");
    }
    return Ok(());
}

fn handle_storefront_install_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut package_id: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut no_profile = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--no-profile" => no_profile = true,
            "--profile" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--profile requires a name"));
                };
                profile = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if source.is_none()
                {
                    source = Some(PathBuf::from(other));
                }
                else if package_id.is_none()
                {
                    package_id = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "storefront install takes a source directory and one package id",
                    ));
                }
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront install needs a source directory")
    })?;
    let package_id = package_id.ok_or_else(|| {
        usage_error("storefront install needs a package id")
    })?;
    let profile = if no_profile
    {
        None
    }
    else
    {
        Some(profile.unwrap_or_else(|| read_active_profile(&game_root)))
    };
    let report = install_storefront_package(
        &game_root,
        &source,
        &package_id,
        profile.as_deref(),
    )?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "installed {} from {}{}",
        report.package_id,
        report.path,
        report
            .profile
            .as_deref()
            .map(|profile| format!(" into profile `{profile}`"))
            .unwrap_or_default()
    );
    return Ok(());
}

fn handle_asset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if let Some(first) = arguments.first()
    {
        if first == "extract"
        {
            return handle_asset_extract_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "replace" || first == "add"
        {
            return handle_asset_replace_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "verify"
        {
            return handle_asset_verify_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
        if first == "remove"
        {
            return handle_asset_remove_command(
                arguments.into_iter().skip(1).collect(),
            );
        }
    }
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("asset needs a subcommand; try `asset inspect <img>`"))?;
    if subcommand != "inspect"
    {
        return Err(usage_error(&format!(
            "unknown asset subcommand `{subcommand}`; expected inspect"
        )));
    }
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    let mut limit = MAX_LIST_LIMIT;
    let mut filter: Option<String> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--limit" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--limit needs a count"))?;
                limit = value
                    .parse::<usize>()
                    .map_err(|err| usage_error(&format!("--limit needs a non-negative integer: {err}")))?;
            }
            "--filter" =>
            {
                filter = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--filter needs text"))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("asset inspect takes one IMG path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset inspect needs an IMG path"))?;
    let info = inspect_img_archive(&path, limit, filter.as_deref())?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("IMG: {}", info.file);
    println!(
        "size: {}; entries: {}; entry bytes: {}; out of bounds: {}",
        human_bytes(info.file_bytes),
        info.entries,
        human_bytes(info.total_entry_bytes),
        info.out_of_bounds
    );
    if let Some(filter) = &info.filter
    {
        println!(
            "filter: {filter} ({} match(es), {} shown)",
            info.matched, info.listed
        );
    }
    for entry in &info.sample
    {
        println!(
            "  {:<24} sector {:>8} {:>5} sector(s) {}{}",
            entry.name,
            entry.offset_sectors,
            entry.streaming_sectors,
            human_bytes(entry.bytes),
            if entry.out_of_bounds {
                " [out of bounds]"
            } else {
                ""
            }
        );
    }
    return Ok(());
}

fn handle_asset_extract_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset extract --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset extract takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset extract needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset extract needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset extract needs --output <new-file>"))?;
    let report = extract_img_entry(&path, &entry, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "extracted {} from {} to {} ({} bytes, {})",
        report.entry,
        report.source,
        report.output,
        report.bytes,
        report.sha256
    );
    return Ok(());
}

fn handle_asset_replace_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut payload: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--payload" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset replace --payload requires a path"));
                };
                payload = Some(PathBuf::from(value));
            }
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset replace --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset replace takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset replace needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset replace needs an entry name"))?;
    let payload =
        payload.ok_or_else(|| usage_error("asset replace needs --payload <file>"))?;
    let output =
        output.ok_or_else(|| usage_error("asset replace needs --output <new-file>"))?;
    let report = replace_img_entry(&path, &entry, &payload, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "{} {} in a derived archive: {} -> {}",
        if report.replaced { "replaced" } else { "added" },
        report.entry,
        report.source,
        report.output
    );
    println!(
        "entries: {}; payload: {} bytes in {} sector(s), {}",
        report.entries,
        report.payload_bytes,
        report.sectors,
        report.payload_sha256
    );
    return Ok(());
}

fn handle_asset_verify_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("asset verify takes one IMG path"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset verify needs an IMG path"))?;
    let report = verify_img_archive(&path)?;
    if json
    {
        print_json_report(&report)?;
        if !report.valid
        {
            return Err(AppError::Usage(format!(
                "IMG {} failed structural verification",
                report.file
            )));
        }
        return Ok(());
    }
    println!(
        "IMG: {} ({} entries, {} bytes) — {}",
        report.file,
        report.entries,
        report.file_bytes,
        if report.valid { "valid" } else { "invalid" }
    );
    for item in &report.out_of_bounds
    {
        println!("  out of bounds: {item}");
    }
    for index in &report.empty_names
    {
        println!("  empty name: entry {index}");
    }
    for item in &report.duplicate_names
    {
        println!("  duplicate name: {item}");
    }
    for item in &report.overlaps
    {
        println!("  overlap: {item}");
    }
    for note in &report.notes
    {
        println!("  {note}");
    }
    if !report.valid
    {
        return Err(AppError::Usage(format!(
            "IMG {} failed structural verification",
            report.file
        )));
    }
    return Ok(());
}

fn handle_asset_remove_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut entry: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("asset remove --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if entry.is_none()
                {
                    entry = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "asset remove takes an IMG path and one entry name",
                    ));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("asset remove needs an IMG path"))?;
    let entry = entry.ok_or_else(|| usage_error("asset remove needs an entry name"))?;
    let output =
        output.ok_or_else(|| usage_error("asset remove needs --output <new-file>"))?;
    let report = remove_img_entry(&path, &entry, &output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "removed {} into a derived archive: {} -> {} ({} entries remain)",
        report.entry, report.source, report.output, report.entries
    );
    return Ok(());
}

fn handle_dev_unlink_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut id: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" =>
            {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error("--profile needs a name"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("dev-unlink takes one package id"));
                }
                id = Some(safe_name(other));
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("dev-unlink needs a package id"))?;
    // Unlinking takes the run lock itself.
    let report = unlink_dev_package(&game_root, &id, profile.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "unlinked {}{}",
        report.id,
        if report.profiles.is_empty()
        {
            String::new()
        }
        else
        {
            format!(" from profile(s): {}", report.profiles.join(", "))
        }
    );
    if report.package_removed
    {
        println!("the local package record and mod config were moved to trash");
    }
    return Ok(());
}

fn handle_dev_link_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut id: Option<String> = None;
    let mut source_subpath: Option<String> = None;
    let mut source: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile needs a name"))?;
                profile = Some(safe_name(&value));
            }
            "--target" => {
                target = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--target needs a game-relative path"))?,
                );
            }
            "--id" => {
                id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--id needs a name"))?,
                );
            }
            "--source" => {
                source_subpath = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source needs a relative path"))?,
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
                if source.is_some()
                {
                    return Err(usage_error("dev-link takes one source folder"));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let Some(source) = source else {
        return Err(usage_error("dev-link needs a working folder"));
    };
    let Some(target) = target else {
        return Err(usage_error("dev-link needs --target <game-relative path>"));
    };
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    // Linking takes the run lock itself.
    let report = link_dev_folder(DevLinkRequest {
        game_root: &game_root,
        profile: &profile,
        source: &source,
        target: &target,
        id: id.as_deref(),
        source_subpath: source_subpath.as_deref(),
    })?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize dev link: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "linked: {} ({} file(s)) from {} into profile {}",
        report.id,
        report.files,
        report.source,
        report.profile
    );
    println!("target: {}", report.target);
    println!("config : {}", report.config);
    println!("manifest: {}", report.manifest);
    return Ok(());
}

/// List the in-place packages (dev links and adopted live folders) with their
/// current file counts and profile state, so the edit → deploy loop can see
/// what is stale or missing.
fn handle_dev_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut refresh = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--refresh" => refresh = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("dev-status takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut packages = collect_local_packages(&game_root, &profile)?;
    let mut refreshed = 0usize;
    if refresh
    {
        for package in &packages
        {
            refresh_local_package(&game_root, &package.id)?;
            refreshed += 1;
        }
        packages = collect_local_packages(&game_root, &profile)?;
    }
    if json
    {
        let text = serde_json::to_string_pretty(&packages)
            .map_err(|err| AppError::Tool(format!("serialize local packages: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {profile}");
    if refreshed > 0
    {
        println!("refreshed {refreshed} package baseline(s)");
    }
    if packages.is_empty()
    {
        println!("no local (in-place) packages");
        return Ok(());
    }
    println!("{} local package(s):", packages.len());
    for package in &packages
    {
        let target = package.target.as_deref().unwrap_or("(live folder)");
        let missing = if package.source_exists
        {
            String::new()
        }
        else
        {
            " [source missing]".to_string()
        };
        let state = if package.in_profile
        {
            if package.enabled
            {
                "enabled"
            }
            else
            {
                "disabled"
            }
        }
        else
        {
            "not in profile"
        };
        println!(
            "  {} [{}]{} {} -> {} ({} file(s){})",
            package.id,
            package.kind,
            missing,
            package.source,
            target,
            package.current_files,
            describe_changed_files(package.recorded_files, package.current_files)
        );
        println!("    profile: {state}");
        if let Some(drift) = &package.drift
        {
            let total = drift.changed.len() + drift.added.len() + drift.removed.len();
            if total == 0
            {
                println!("    files: unchanged since link");
            }
            else
            {
                println!(
                    "    files since link: {} changed, {} added, {} removed",
                    drift.changed.len(),
                    drift.added.len(),
                    drift.removed.len()
                );
                print_drift_paths("changed", &drift.changed);
                print_drift_paths("added", &drift.added);
                print_drift_paths("removed", &drift.removed);
            }
        }
    }
    return Ok(());
}

/// Print at most a readable number of drifted paths per category.
fn print_drift_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(PATH_LIST_LIMIT)
    {
        println!("      {label}: {path}");
    }
    if paths.len() > PATH_LIST_LIMIT
    {
        println!("      {label}: … and {} more", paths.len() - PATH_LIST_LIMIT);
    }
}

/// The `changed: N -> M` suffix for a linked package, or nothing when the
/// file counts agree.
fn describe_changed_files(recorded_files: usize, current_files: usize) -> String
{
    if current_files == recorded_files
    {
        return String::new();
    }
    return format!(", changed: {recorded_files} -> {current_files} file(s)");
}

/// Read the game domain and numeric mod id that follow `--nexus`.
fn parse_nexus_flag(
    iter: &mut std::vec::IntoIter<String>,
) -> Result<(String, u64), AppError>
{
    let Some(domain) = iter.next() else {
        return Err(usage_error("--nexus requires a game domain"));
    };
    let Some(id) = iter.next() else {
        return Err(usage_error("--nexus requires a mod id"));
    };
    let id = id
        .parse::<u64>()
        .map_err(|err| usage_error(&format!("--nexus mod id must be an integer: {err}")))?;
    return Ok((domain, id));
}

/// Import a composed package into the library and add it to the profile it was
/// built from, so a remixed pack is usable in one step.
fn import_composed_package(
    game_root: &Path,
    profile: &str,
    output: &Path,
) -> Result<(), AppError>
{
    let import_options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: profile.to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let _run_lock = acquire_run_lock(game_root)?;
    import_package_with_options(
        output,
        &import_options,
        OptionSelection::DeclaredOnly,
        RootRefresh::Keep,
    )?;
    let config = state_directory(game_root)
        .join("mods")
        .join(package_id(output))
        .join("mod.json");
    add_mod_to_profile_json(game_root, profile, &config)?;
    println!("imported composed package: {}", package_id(output));
    return Ok(());
}

/// Note that retention pruned snapshot directories still listed in the
/// append-only provenance log.
fn print_pruned_snapshot_note(pruned: usize)
{
    if pruned > 0
    {
        println!(
            "({pruned} snapshot(s) were pruned by retention; their provenance is kept but they cannot be restored)"
        );
    }
}

/// ModLoader asset conflicts printed by the `conflicts` command. Two sandbox
/// folders providing one asset never share a path, so the file conflicts
/// cannot show them; ModLoader keeps the highest-priority copy, or merges a
/// data file entry by entry.
pub(crate) fn print_modloader_asset_conflicts(conflicts: &[crate::planning::ModLoaderConflict])
{
    if conflicts.is_empty()
    {
        return;
    }
    println!(
        "{} ModLoader asset conflict(s) (the highest priority wins when the game starts):",
        conflicts.len()
    );
    for conflict in conflicts
    {
        let folders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        let winner = conflict.contenders.first().map(|contender| contender.folder.as_str()).unwrap_or("");
        let note = if conflict.mergeable
        {
            " [mergeable: ModLoader merges entries]"
        }
        else if conflict.ambiguous
        {
            " [tied priority: the winner is unspecified]"
        }
        else
        {
            ""
        };
        println!("  {} -> winner {winner} (by priority: {}){note}", conflict.asset, folders.join(", "));
    }
}

/// Shared non-file conflicts printed by the `conflicts` command: a file both
/// copied and written by an external step, and runtime/bootstrap files more
/// than one mod provides. Neither is decided by load order.
pub(crate) fn print_shared_non_file_conflicts(
    cross_kind: &[CrossKindCollision],
    bootstrap: &[BootstrapCollision],
)
{
    if !cross_kind.is_empty()
    {
        println!(
            "{} file(s) are both copied by a mod and written by another mod's external-tool step (the step overwrites the copy; apply one):",
            cross_kind.len()
        );
        for collision in cross_kind.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
        if cross_kind.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                cross_kind.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
    if !bootstrap.is_empty()
    {
        println!(
            "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy these; install one provider's layer by hand):",
            bootstrap.len()
        );
        for collision in bootstrap.iter().take(CROSS_KIND_ROWS_SHOWN)
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
        if bootstrap.len() > CROSS_KIND_ROWS_SHOWN
        {
            println!(
                "  … and {} more",
                bootstrap.len() - CROSS_KIND_ROWS_SHOWN
            );
        }
    }
}

/// ` [apply: X]` for a recorded provider decision, empty otherwise.
fn apply_suffix(chosen: Option<&str>) -> String
{
    return chosen
        .map(|chosen| format!(" [apply: {chosen}]"))
        .unwrap_or_default();
}
/// Read-only Steam state for registered installs: app ids, library roots,
/// manifest names and workshop item counts. Steam owns this data; the manager
/// only reports it.
/// Read-only Special K state: the install folder, blacklist/whitelist counts
/// and which registered games are matched or have a local profile.
fn handle_special_k_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut root_override: Option<PathBuf> = None;
    let mut game_root: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--root" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--root needs a path"))?;
                root_override = Some(PathBuf::from(value));
            }
            "--game" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--game needs a path"))?;
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    let subcommand = positional
        .first()
        .cloned()
        .unwrap_or_else(|| "status".to_string());
    if subcommand == "local"
    {
        return handle_special_k_local_command(
            &positional,
            game_root,
            root_override,
            OutputMode::from_json(json),
        );
    }
    if subcommand != "status" && subcommand != "logs"
    {
        return Err(usage_error("sk supports `status`, `logs` or `local`"));
    }
    let roots: Vec<(String, PathBuf)> = match game_root
    {
        Some(root) if root.is_dir() => vec![(String::from("game"), root)],
        Some(root) =>
        {
            return Err(usage_error(&format!(
                "game folder not found: {}",
                root.display()
            )));
        }
        None =>
        {
            load_instances()
                .into_iter()
                .filter(|instance| Path::new(&instance.root).is_dir())
                .map(|instance| (instance.id, PathBuf::from(&instance.root)))
                .collect()
        }
    };
    let steam = collect_steam_status(&roots);
    let instances = steam_instance_names(&steam);
    let special_k_root = match root_override
    {
        Some(root) => root,
        None =>
        {
            default_special_k_roots()
                .into_iter()
                .find(|path| path.is_dir())
                .ok_or_else(|| usage_error("Special K not found; pass --root <folder>"))?
        }
    };
    if subcommand == "logs"
    {
        return special_k_logs_report(OutputMode::from_json(json), &special_k_root, &instances);
    }
    let status = collect_special_k_status(&special_k_root, &instances)?;
    if json
    {
        let text = serde_json::to_string_pretty(&status)
            .map_err(|err| AppError::Tool(format!("serialize Special K status: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_special_k_status(&status));
    return Ok(());
}

/// `sk local install|remove|status [profile]`: the manager-owned local Special K
/// wrapper (a `d3d9.dll` proxy plus a tuned `SpecialK.ini`) in an environment.
/// The positional that names the profile for the local Special K command.
const PROFILE_ARGUMENT_INDEX: usize = 2;

fn handle_special_k_local_command(
    positional: &[String],
    game_root: Option<PathBuf>,
    special_k_root: Option<PathBuf>,
    output: OutputMode,
) -> Result<(), AppError>
{
    let action = positional.get(1).map(String::as_str).unwrap_or("status");
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = positional
        .get(PROFILE_ARGUMENT_INDEX)
        .cloned()
        .unwrap_or_else(|| read_active_profile(&game_root));
    let status = match action
    {
        "install" => crate::workspace::install_special_k_local(
            &game_root,
            &profile,
            special_k_root.as_deref(),
        ),
        "remove" => crate::workspace::remove_special_k_local(&game_root, &profile),
        "status" => crate::workspace::special_k_local_status(
            &game_root,
            &profile,
            special_k_root.as_deref(),
        ),
        other =>
        {
            return Err(usage_error(&format!(
                "sk local supports install, remove or status; not `{other}`"
            )));
        }
    }?;
    if output.is_json()
    {
        print_json_report(&status)?;
        return Ok(());
    }
    println!("Special K local wrapper for profile `{}`", status.profile);
    println!("enabled: {}", status.enabled);
    println!("installed: {}", status.installed);
    if let Some(root) = &status.environment_root
    {
        println!("environment: {root}");
    }
    if let Some(source) = &status.source
    {
        println!("Special K payload: {source}");
    }
    if let Some(proxy) = &status.proxy
    {
        println!("proxy: {proxy}");
    }
    if let Some(config) = &status.config
    {
        println!("config: {config}");
    }
    return Ok(());
}

fn handle_steam_command(arguments: Vec<String>) -> Result<(), AppError>
{
    if arguments.first().map(String::as_str) == Some("intercept")
    {
        return handle_steam_intercept_command(arguments.into_iter().skip(1).collect());
    }
    let mut json = false;
    let mut library: Option<PathBuf> = None;
    let mut subcommand: Option<String> = None;
    let mut selector: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--library" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--library needs a path"))?;
                library = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if subcommand.is_none()
                {
                    subcommand = Some(other.to_string());
                }
                else if selector.is_none()
                {
                    selector = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("steam takes at most one selector"));
                }
            }
        }
    }
    let subcommand = subcommand.unwrap_or_else(|| "status".to_string());
    return match subcommand.as_str()
    {
        "status" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam status takes no selector"));
            }
            steam_status_report(json)
        }
        "libraries" =>
        {
            if selector.is_some()
            {
                return Err(usage_error("steam libraries takes no selector"));
            }
            steam_libraries_report(json)
        }
        "workshop" =>
        {
            let Some(selector) = selector else
            {
                return Err(usage_error(
                    "steam workshop needs an app id or registered instance id",
                ));
            };
            steam_workshop_report(OutputMode::from_json(json), &selector, library.as_deref())
        }
        _ => Err(usage_error("steam supports `status`, `libraries` and `workshop`")),
    };
}

fn steam_libraries_report(json: bool) -> Result<(), AppError>
{
    let roots: Vec<PathBuf> = load_instances()
        .into_iter()
        .map(|instance| PathBuf::from(instance.root))
        .collect();
    let inventory = collect_steam_library_inventory(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize steam libraries: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_steam_libraries(&inventory));
    return Ok(());
}

/// Print or serialize Steam's installed workshop items for one app, resolved
/// either from a registered instance id or from a numeric app id plus
/// `--library`.
fn steam_workshop_report(
    json: OutputMode,
    selector: &str,
    library_override: Option<&Path>,
) -> Result<(), AppError>
{
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
    let statuses = collect_steam_status(&roots);
    let mut library = library_override.map(Path::to_path_buf);
    let mut app_id: Option<String> = None;
    if let Some(status) = statuses
        .iter()
        .find(|status| status.instance_id.eq_ignore_ascii_case(selector))
    {
        app_id = status.app_id.clone();
        if library.is_none()
        {
            library = status.library.clone().map(PathBuf::from);
        }
    }
    if app_id.is_none()
    {
        let app_id_from_selector = is_app_id_shaped(selector).then(|| selector.to_string());
        app_id = app_id_from_selector;
    }
    let Some(app_id) = app_id
    else
    {
        return Err(usage_error(
            "selector is neither a registered instance id nor a numeric app id",
        ));
    };
    // The install's own Steam library wins over an arbitrary registered one:
    // a game installed in G:/SteamLibrary may have its workshop manifest there
    // even when no registered instance points at that drive.
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = library
    {
        candidates.push(path);
    }
    if let Some(path) = steam_library_root_for_game(&default_game_root_path())
    {
        candidates.push(path);
    }
    for status in statuses
        .iter()
        .filter(|status| status.app_id.as_deref() == Some(app_id.as_str()))
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    for status in &statuses
    {
        if let Some(path) = &status.library
        {
            candidates.push(PathBuf::from(path));
        }
    }
    let mut seen = BTreeSet::new();
    candidates.retain(|path| seen.insert(path.clone()));
    let manifest_for = |library: &Path| {
        library
            .join("steamapps")
            .join("workshop")
            .join(format!("appworkshop_{app_id}.acf"))
            .is_file()
    };
    let library = candidates
        .iter()
        .find(|library| manifest_for(library))
        .cloned()
        .or_else(|| candidates.into_iter().next())
        .ok_or_else(|| usage_error("no Steam library known; pass --library <path>"))?;
    let inventory = collect_workshop_inventory(&library, &app_id)?;
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&inventory)
            .map_err(|err| AppError::Tool(format!("serialize workshop inventory: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("{}", render_workshop_inventory(&inventory));
    return Ok(());
}
/// Print the profile-wide line evidence behind text conflicts: one header per
/// target, then each provider's role, comparison and keyed line differences.
fn print_conflict_differences(report: &ConflictDifferenceReport, line_limit: Option<usize>)
{
    println!("profile: {}", report.profile);
    let cap_note = if report.truncated > 0
    {
        format!(" ({} not shown; raise --limit)", report.truncated)
    }
    else
    {
        String::new()
    };
    println!(
        "{} file conflict(s); {} with line-level differences; {} byte-identical (providers ship the same file); {} protected (a run never copies them); {} documentation-only; {} undecided (conflicting winner claims); {} without line review (binary or unreadable copies){cap_note}",
        report.conflicts,
        report.with_differences,
        report.identical,
        report.protected,
        report.documentation,
        report.undecided.len(),
        report.without_line_review
    );
    for entry in &report.undecided
    {
        println!(
            "  {} (providers: {}) undecided by winner claims: {}; no mod would copy it",
            entry.target,
            entry.providers.join(", "),
            entry.claims.join(", ")
        );
    }
    for entry in &report.entries
    {
        println!(
            "{} winner={} (providers: {})",
            entry.target,
            entry.winner,
            entry.providers.join(", ")
        );
        for difference in &entry.differences
        {
            let source = difference
                .source
                .as_deref()
                .unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines, line_limit);
            let no_keyed_lines = difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty();
            if no_keyed_lines
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
}

/// Print keyed line differences: a record on both sides reads as one override
/// with both line numbers; one-sided lines are labelled as added or omitted.
/// `line_limit` caps the pairs printed per provider comparison (the JSON report
/// stays complete) and says how many were left out.
fn print_line_differences(
    winner_lines: &[LineAt],
    loser_lines: &[LineAt],
    line_limit: Option<usize>,
)
{
    let pairs = pair_lines_by_key(winner_lines, loser_lines);
    let shown = line_limit.map_or(pairs.len(), |limit| limit.min(pairs.len()));
    for pair in pairs.iter().take(shown)
    {
        print_line_pair(pair);
    }
    if shown < pairs.len()
    {
        println!(
            "    ... {} more difference(s); raise --lines or use --json",
            pairs.len() - shown
        );
    }
}

fn print_line_pair(pair: &LinePair)
{
    match (&pair.winner, &pair.loser)
    {
        (Some(winner), Some(loser)) =>
        {
            println!(
                "    override `{}`: winner L{}: {}",
                pair.key, winner.line, winner.text
            );
            println!("                      loser  L{}: {}", loser.line, loser.text);
        }
        (Some(winner), None) => {
            println!("    winner adds L{}: {}", winner.line, winner.text);
        }
        (None, Some(loser)) => {
            println!(
                "    loser only L{} (not in the winner): {}",
                loser.line, loser.text
            );
        }
        (None, None) =>
        {}
    }
}

fn handle_option_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let option = cursor.required("option")?;
    let state = cursor.required("on or off")?;
    let enabled = parse_on_off(&state)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let report: OptionSelectionReport = set_mod_option(
        &game_root,
        &mod_id,
        &option,
        if enabled
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    )?;
    let state = if report.enabled { "selected" } else { "cleared" };
    let selected = if report.included_options.is_empty()
    {
        String::new()
    }
    else
    {
        format!("; selected: {}", report.included_options.join(", "))
    };
    println!(
        "{} option `{}` {state} ({} install root(s)){selected}",
        report.mod_id, report.option, report.install_root_count
    );
    return Ok(());
}
fn handle_steam_intercept_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "status".to_string();
    let mut game_roots: Vec<PathBuf> = Vec::new();
    let mut account: Option<String> = None;
    let mut steam_root: Option<PathBuf> = None;
    let mut localconfig: Option<PathBuf> = None;
    let mut shim: Option<PathBuf> = None;
    let mut yes = false;
    let mut dry_run = false;
    let mut replace = false;
    let mut json = false;
    let mut iter = arguments.into_iter();
    let mut first = true;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--all" => {}
            "--yes" => yes = true,
            "--dry-run" => dry_run = true,
            "--replace" => replace = true,
            "--json" => json = true,
            "--game" =>
            {
                game_roots.push(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--game needs a path"))?,
                ));
            }
            "--account" =>
            {
                account = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--account needs an id"))?,
                );
            }
            "--steam-root" =>
            {
                steam_root = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--steam-root needs a path"))?,
                ));
            }
            "--localconfig" =>
            {
                localconfig = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--localconfig needs a path"))?,
                ));
            }
            "--shim" =>
            {
                shim = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--shim needs a path"))?,
                ));
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if first
                {
                    action = other.to_string();
                    first = false;
                }
                else
                {
                    return Err(usage_error(&format!(
                        "unexpected argument `{other}`; game roots use --game"
                    )));
                }
            }
        }
    }
    let manager = std::env::current_exe()?;
    let shim = shim.unwrap_or_else(|| {
        manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"))
    });
    let request = SteamInterceptRequest {
        game_roots: &game_roots,
        shim: &shim,
        manager: &manager,
        account: account.as_deref(),
        steam_root: steam_root.as_deref(),
        localconfig: localconfig.as_deref(),
        replace,
        dry_run,
    };
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if action != "status" && !yes && !dry_run
    {
        return Err(usage_error(
            "steam intercept changes Steam launch options; re-run with --yes (or --dry-run)",
        ));
    }
    if action == "restore-backup"
    {
        let backup = restore_steam_intercept_backup(&request)?;
        if json
        {
            print_json_report(&serde_json::json!({"restored": backup, "dry_run": dry_run}))?;
        }
        else if dry_run
        {
            println!("would restore Steam config from {} (dry run; nothing written)", backup.display());
        }
        else
        {
            println!("restored Steam config from {}", backup.display());
        }
        return Ok(());
    }
    let report = match action.as_str()
    {
        "install" => install_steam_intercept(&request)?,
        "remove" => remove_steam_intercept(&request)?,
        "status" => status_steam_intercept(&request)?,
        _ =>
        {
            return Err(usage_error(
                "steam intercept supports `install`, `status`, `remove` and `restore-backup`",
            ));
        }
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize Steam intercept report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "steam intercept {}: {} app(s), {} change(s)",
        action,
        report.targets.len(),
        report.changed
    );
    println!("localconfig: {}", report.localconfig);
    println!("account    : {}", report.account);
    if let Some(backup) = &report.backup
    {
        println!("backup     : {backup}");
    }
    if report.steam_running
    {
        println!("warning: Steam is running; close it before changing launch options");
    }
    for target in &report.targets
    {
        println!("{}  {}", target.app_id, target.display_name);
        println!("  root   : {}", target.game_root);
        println!("  current: {}", display_option(&target.current));
        if action == "install"
        {
            println!("  next   : {}", display_option(&target.proposed));
        }
    }
    return Ok(());
}

fn display_option(value: &str) -> String
{
    if value.trim().is_empty()
    {
        return "(none)".to_string();
    }
    return value.to_string();
}
#[cfg(test)]
mod usage_coverage_tests
{
    use crate::prelude::FixtureValue;

    #[test]
    fn an_authorized_deployment_installs_the_plan_it_authorized()
    {
        // A deploy operation authorizes the plan its preview built, with the
        // mod's stored option choices. `install --operation` then built its
        // plan without them, so it installed a different set of files than
        // the one the owner approved.
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-operation-plan-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("package");
        for (folder, file) in an_authorized_deployment_installs_the_plan_it_authorized_cases()
        {
            fs::create_dir_all(package.join(folder)).fixture("package");
            fs::write(package.join(folder).join(file), b"texture").fixture("payload");
        }
        let config = crate::prelude::state_directory(&game_root)
            .join("mods")
            .join(crate::prelude::package_id(&package))
            .join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"package","package":"x","included_options":["Optional HD"],"install_roots":[]}"#,
        )
        .fixture("the mod's stored option choice");
        let proposed = crate::workspace::propose_deploy_operation(
            &game_root,
            &package,
            crate::workspace::OptionSelection::DeclaredOnly,
        )
        .fixture("propose");
        let digest = proposed
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--operation".to_string(),
            proposed.operation.id.clone(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the authorized plan");

        let installed = crate::prelude::collect_files_recursive(&game_root.join("modloader")).unwrap_or_default();
        assert!(
            installed.iter().any(|file| file.file_name().is_some_and(|name| name == "demo_hd.txd")),
            "the authorized option is installed: {installed:?}"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `an_authorized_deployment_installs_the_plan_it_authorized`, declared apart from the logic that reads them.
    fn an_authorized_deployment_installs_the_plan_it_authorized_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![("modloader/demo", "demo.txd"), ("Optional HD/modloader/demo", "demo_hd.txd")];
    }
    #[test]
    fn a_permanent_install_installs_the_archive_a_package_carries()
    {
        // Extraction unpacks an archive the package carries, but the plan
        // was built from the package's own listing: one opaque `Car.zip`. It
        // had nothing to copy, and the install failed with "install plan has
        // no operations" for a package that import handles.
        let CarrierFixture { root, game_root, package } = carrier_fixture("install-carrier");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the carried mod");

        let installed = installed_names(&game_root);
        assert!(
            installed.iter().any(|name| name == "car.dff") && installed.iter().any(|name| name == "car.txd"),
            "the carried archive's files are installed: {installed:?}"
        );
        let scratch: Vec<_> = std::fs::read_dir(crate::prelude::state_directory(&game_root).join("tmp"))
            .map(|entries| entries.flatten().map(|entry| entry.file_name()).collect())
            .unwrap_or_default();
        assert!(scratch.is_empty(), "the analysis scratch is removed: {scratch:?}");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_new_mod_config_describes_the_archive_a_package_carries()
    {
        // A config written straight from a package keeps no library source,
        // so a run extracts the package, unpacking the archive it carries.
        // Its roots came from the carrier's own listing (one opaque
        // `Car.zip`), so the mod deployed nothing.
        let CarrierFixture { root, game_root, package } = carrier_fixture("config-new-carrier");

        super::handle_config_new_command(vec![
            package.display().to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("write the mod config");

        let config = crate::parsing::read_mod_config_json(
            &crate::prelude::state_directory(&game_root)
                .join("mods")
                .join(crate::prelude::package_id(&package))
                .join("mod.json"),
        )
        .fixture("read the mod config");
        let sources: Vec<&str> = config.install_roots.iter().map(|root| root.source.as_str()).collect();
        assert!(
            sources.iter().any(|source| source.to_ascii_lowercase().contains("modloader")),
            "the config installs the carried content: {sources:?}"
        );
        // The roots name folders of the tree a run extracts.
        let staged = crate::parsing::extract_archive_to_named_staging(&package, &game_root, &config.id)
            .fixture("extract as a run does");
        for source in &sources
        {
            assert!(staged.join(source).exists(), "{source} is in the extracted package");
        }
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_deploy_operation_authorizes_and_installs_the_archive_a_package_carries()
    {
        // The proposal previewed the carrier's own listing, so the owner
        // was shown, and authorized, a plan that copies nothing.
        let CarrierFixture { root, game_root, package } = carrier_fixture("deploy-carrier");
        let proposed = crate::workspace::propose_deploy_operation(
            &game_root,
            &package,
            crate::workspace::OptionSelection::DeclaredOnly,
        )
        .fixture("propose");
        let preview = crate::workspace::preview_import_operation(
            &package,
            &game_root,
            crate::workspace::OptionSelection::DeclaredOnly,
            None,
        )
        .fixture("preview");
        assert!(
            // literal: allow: the fixture value is the specimen under judgment
            preview.operations.iter().any(|operation| operation.file_count == 2),
            "the proposal shows the carried files: {:?}",
            preview.operations.iter().map(|operation| &operation.source_root).collect::<Vec<_>>()
        );
        let digest = proposed
            .operation
            .proposal
            .as_ref()
            .fixture("proposal")
            .authorization_digest
            .clone();
        crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).fixture("authorize");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--operation".to_string(),
            proposed.operation.id.clone(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("install the authorized plan");

        let installed = installed_names(&game_root);
        assert!(
            installed.iter().any(|name| name == "car.dff"),
            "the authorized carried files are installed: {installed:?}"
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_rollback_rebuilds_the_default_profiles_environment_when_none_was_chosen()
    {
        // With no profile ever selected the default profile is the active
        // one, but the rollback read the active-profile marker itself and,
        // finding none, skipped the rebuild: the built environment kept
        // launching the version the user had just rolled back.
        use std::fs;
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-rollback-env-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("game");
        // literal: allow: the fixture value is the specimen under judgment
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = root.join("Pack");
        let payload = package.join("modloader").join("pack").join("a.dff");
        fs::create_dir_all(payload.parent().fixture("payload dir")).fixture("payload dir");
        fs::write(&payload, b"one").fixture("version one");
        let options = crate::prelude::CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            crate::workspace::import_package_with_options(
                &package,
                &options,
                crate::workspace::OptionSelection::DeclaredOnly,
                crate::workspace::RootRefresh::Keep,
            )
            .fixture("import");
        };
        import();
        let mod_id = crate::prelude::package_id(&package);
        let config = crate::prelude::state_directory(&game_root).join("mods").join(&mod_id).join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game_root, "default", &config).fixture("add to profile");
        fs::write(&payload, b"two").fixture("version two");
        import();
        let built = crate::workspace::build_environment(&game_root, "default").fixture("build");
        // The environment names ModLoader folders by priority (`100_pack`).
        let deployed = crate::prelude::collect_files_recursive(std::path::Path::new(&built.environment_root))
            .fixture("list the environment")
            .into_iter()
            .find(|file| file.file_name().is_some_and(|name| name == "a.dff"))
            .fixture("the mod is deployed");
        assert_eq!(fs::read_to_string(&deployed).fixture("deployed"), "two");
        assert!(
            !crate::prelude::state_directory(&game_root).join("active-profile").exists(),
            "no profile was ever selected"
        );

        super::handle_mod_rollback_command(vec![
            mod_id.clone(),
            "--yes".to_string(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .fixture("roll back");

        assert_eq!(
            fs::read_to_string(&deployed).fixture("deployed after rollback"),
            "one",
            "the environment launches the restored version"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_update_archive_is_matched_to_its_mod_whatever_the_id_spelling()
    {
        // Mod ids are normalised names (`skygfx`); `--archive SkyGFX=…` was
        // stored as typed, matched no item, and the update was reported as
        // skipped-unverified with the archive the user supplied unused.
        let archives = super::parse_archives(&["SkyGFX=C:/downloads/SkyGFX-4.2.zip".to_string()])
            .fixture("parse");
        assert_eq!(
            archives.get("skygfx"),
            Some(&std::path::PathBuf::from("C:/downloads/SkyGFX-4.2.zip"))
        );
    }

    #[test]
    fn every_game_flag_names_the_folder_the_game_runs_from()
    {
        use crate::prelude::*;
        let wrapper = env::temp_dir().join(format!(
            "sa-mod-manager-game-flag-wrapper-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let inner = wrapper.join("GTAIV");
        fs::create_dir_all(&inner).fixture("create fixture");
        fs::write(inner.join("GTAIV.exe"), b"exe").fixture("write fixture");
        let plain = wrapper.join("not-a-game");
        fs::create_dir_all(&plain).fixture("create a folder that is no install");
        let mut arguments = vec![
            "deploy".to_string(),
            "--game".to_string(),
            wrapper.display().to_string(),
            "--game".to_string(),
            plain.display().to_string(),
        ];
        super::normalize_game_flag_arguments(&mut arguments).fixture("both folders exist");
        assert_eq!(arguments[super::SECOND_ARGUMENT_INDEX], inner.display().to_string());
        assert_eq!(arguments[super::FOURTH_ARGUMENT_INDEX], plain.display().to_string(), "a non-install is left as given");
        let mut mistyped = vec!["profiles".to_string(), "--game".to_string(), wrapper.join("missing").display().to_string()];
        assert!(super::normalize_game_flag_arguments(&mut mistyped).is_err(), "a folder that does not exist is refused");
        fs::remove_dir_all(&wrapper).fixture("remove fixture");
    }

    #[test]
    fn every_dispatched_command_has_a_usage_line()
    {
        let labels = usage_labels();
        let missing: Vec<&str> = dispatch_commands()
            .into_iter()
            .filter(|command| !labels.contains(command))
            .collect();
        assert!(missing.is_empty(), "commands without usage lines: {missing:?}");
    }

    fn usage_labels() -> Vec<&'static str>
    {
        let mut labels = Vec::new();
        for line in usage_source().lines()
        {
            let Some(rest) = line.trim_start().strip_prefix("\"  ") else {
                continue;
            };
            let label = rest
                .split(|character: char| character.is_whitespace())
                .next()
                .unwrap_or("");
            if !label.is_empty() && !labels.contains(&label)
            {
                labels.push(label);
            }
        }
        return labels;
    }

    fn dispatch_commands() -> Vec<&'static str>
    {
        let mut commands = Vec::new();
        for line in dispatch_source().lines()
        {
            let trimmed = line.trim_start();
            let Some(rest) = trimmed.strip_prefix('"') else {
                continue;
            };
            let Some(end) = rest.find('"') else {
                continue;
            };
            let command = &rest[..end];
            let arm = &rest[end..];
            let is_flag = command.starts_with('-');
            if is_flag || !arm.contains(" => handle")
            {
                continue;
            }
            if !commands.contains(&command)
            {
                commands.push(command);
            }
        }
        return commands;
    }

    /// The source the dispatch and usage scans read. Every top-level command the
    /// dispatcher accepts must have a help line, so a new verb cannot ship
    /// undiscoverable.
    const CLI_SOURCE: &str = include_str!("cli.rs");

    /// The top-level dispatcher: `dispatch_command`, through its closing brace.
    fn dispatch_source() -> &'static str
    {
        return source_item("fn dispatch_command(", "}");
    }

    /// The usage table: `COMMAND_USAGE_LINES`, through its closing bracket.
    fn usage_source() -> &'static str
    {
        return source_item("const COMMAND_USAGE_LINES", "];");
    }

    /// One top-level item of the CLI source, from its header through the first
    /// line that is exactly its closing token.
    fn source_item(header: &str, closing_line: &str) -> &'static str
    {
        let start = CLI_SOURCE.find(header).expect("the CLI source declares the item");
        let item = CLI_SOURCE.get(start..).expect("the header starts inside the source");
        let mut length: usize = 0;
        for line in item.split_inclusive('\n')
        {
            length = length.saturating_add(line.len());
            if line.trim_end() == closing_line
            {
                return item.get(..length).expect("the item ends inside the source");
            }
        }
        panic!("`{header}` is not closed by a `{closing_line}` line");
    }

    /// A package archive that only carries another archive (`Car v1.zip`
    /// holding `Car.zip`), the way many mods are downloaded.
    fn write_carrier_package(root: &std::path::Path) -> std::path::PathBuf
    {
        use std::io::Write;
        let zip_of = |entries: &[(&str, &[u8])]| -> Vec<u8> {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            for (name, bytes) in entries
            {
                zip.start_file(*name, zip::write::SimpleFileOptions::default()).fixture("zip entry");
                zip.write_all(bytes).fixture("zip bytes");
            }
            return zip.finish().fixture("finish zip").into_inner();
        };
        let inner = zip_of(&[
            ("modloader/Car/car.dff", b"model"),
            ("modloader/Car/car.txd", b"texture"),
        ]);
        let package = root.join("Car v1.zip");
        std::fs::write(&package, zip_of(&[("Car.zip", &inner)])).fixture("carrier package");
        return package;
    }

    struct CarrierFixture
    {
        root: std::path::PathBuf,
        game_root: std::path::PathBuf,
        package: std::path::PathBuf,
    }

    fn carrier_fixture(name: &str) -> CarrierFixture
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game_root = root.join("game");
        std::fs::create_dir_all(&game_root).fixture("game");
        std::fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("exe");
        let package = write_carrier_package(&root);
        return CarrierFixture {
            root,
            game_root,
            package,
        };
    }

    fn installed_names(game_root: &std::path::Path) -> Vec<String>
    {
        return crate::prelude::collect_files_recursive(&game_root.join("modloader"))
            .unwrap_or_default()
            .iter()
            .filter_map(|file| file.file_name().map(|name| name.to_string_lossy().to_string()))
            .collect();
    }
}
