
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
