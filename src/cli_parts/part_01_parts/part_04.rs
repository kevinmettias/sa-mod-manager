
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
