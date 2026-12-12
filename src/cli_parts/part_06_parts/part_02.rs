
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
