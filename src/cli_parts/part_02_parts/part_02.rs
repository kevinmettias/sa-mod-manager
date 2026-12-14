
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
