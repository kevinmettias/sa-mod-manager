/// How many trailing log lines a report quotes.
const LOG_TAIL_LINES: usize = 40;
use crate::workspace::ProfileRenameRequest;

/// Whether a `profile-*`/`step-*` verb enables or clears its setting.
#[derive(Clone, Copy)]
enum Toggle
{
    Enable,
    Disable,
}

impl Toggle
{
    fn enabled(self) -> bool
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
    let ignore = toggle.enabled();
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
    let skip = toggle.enabled();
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
                        .map_err(|_| usage_error("--retention requires a positive integer"))?,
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
    let clear = clear.enabled();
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
    let set = toggle.enabled();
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
    let set = toggle.enabled();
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
    let recorded = if apply
    {
        apply_step_suggestions(&game_root, &profile, &report.suggestions)?
    }
    else
    {
        0
    };
    if json
    {
        let document = serde_json::json!({
            "profile": report.profile,
            "shared": report.shared,
            "undecided": report.undecided,
            "applied": recorded,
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
        println!("applied {recorded} decision(s)");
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
                .map_err(|_| usage_error("priority must be a number or `off`"))?,
        )
    };
    return set_profile_folder_priority(
        &game_root,
        &safe_name(&profile),
        &folder,
        priority,
    );
}

fn handle_profile_rename_command(arguments: Vec<String>) -> Result<(), AppError>
{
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
    // Optional `--game <path>` must lead; the profile name follows, then every
    // remaining token becomes a launch argument (so args may start with `-`).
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
    let launch_args: Vec<String> = iter.collect();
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
    let game_root = optional_game_root_from_raw_arguments(arguments);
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
    let game_root = optional_game_root_from_raw_arguments(arguments);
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
    let game_root = optional_game_root_from_raw_arguments(arguments);
    return list_profiles(&game_root);
}

fn handle_profile_new_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let name = cursor.required("profile name")?;
    let game_root = optional_game_root_from_cli_arguments(cursor);
    return create_profile(&game_root, &safe_profile_name_warned(&name));
}

fn optional_game_root_from_cli_arguments(cursor: CliArguments) -> PathBuf
{
    let remaining_arguments = cursor.remaining();
    return optional_game_root_from_raw_arguments(remaining_arguments);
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
    let mut iter = arguments.into_iter();
    let first = iter.next();
    if first.as_deref() == Some("version")
    {
        return handle_game_version_command(iter.collect());
    }
    let game_root = optional_game_root_from_raw_arguments(iter.collect());
    return inspect_game(&game_root);
}

fn handle_logs_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let game_root = optional_game_root_from_raw_arguments(arguments);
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

fn rollback_from_arguments(arguments: Vec<String>, label: &str) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let journal = cursor.required(label)?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let journal_path = PathBuf::from(journal);
    return rollback_journal(&journal_path, &game_root);
}

fn game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_game_root_from_arguments(remaining_arguments, fallback_game_root);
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

fn optional_game_root_from_raw_arguments(arguments: Vec<String>) -> PathBuf
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG => cursor
            .next_optional()
            .map(PathBuf::from)
            .unwrap_or_else(default_game_root_path),
        Some(path) => PathBuf::from(path),
        None => default_game_root_path(),
    };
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

struct ForeignApplyRequest
{
    path: PathBuf,
    game_root: Option<PathBuf>,
    profile: Option<String>,
    apply: bool,
    json: bool,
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
fn looks_like_app_id(selector: &str) -> bool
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
