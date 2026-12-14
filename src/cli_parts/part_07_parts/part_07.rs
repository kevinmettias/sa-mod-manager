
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
