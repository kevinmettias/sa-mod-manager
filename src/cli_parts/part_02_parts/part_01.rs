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
