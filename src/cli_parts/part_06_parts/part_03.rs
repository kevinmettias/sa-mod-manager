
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
