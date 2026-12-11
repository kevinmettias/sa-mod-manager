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

fn write_profile_mix_plan(path: &Path, picks: &[PresetMixPlanPick]) -> Result<(), AppError>
{
    let document = preset_mix_plan_document(picks);
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
    write_text_atomic(path, &format!("{text}\n"))?;
    println!("plan: {}", path.display());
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
                .retain(|target| winner_pattern_matches(pattern, &target.target));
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
                pid = Some(value.parse::<u32>().map_err(|_| {
                    usage_error("--pid requires an integer process id")
                })?);
            }
            "--heartbeat-secs" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--heartbeat-secs requires a number"));
                };
                heartbeat_secs = value.parse::<u64>().map_err(|_| {
                    usage_error("--heartbeat-secs requires a positive integer")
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
            "--nexus" => {
                let Some(domain) = iter.next() else {
                    return Err(usage_error("--nexus requires a game domain"));
                };
                let Some(id) = iter.next() else {
                    return Err(usage_error("--nexus requires a mod id"));
                };
                let id = id.parse::<u64>().map_err(|_| {
                    usage_error("--nexus mod id must be an integer")
                })?;
                nexus = Some((domain, id));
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
            "--nexus" => {
                let Some(domain) = iter.next() else {
                    return Err(usage_error("--nexus requires a game domain"));
                };
                let Some(id) = iter.next() else {
                    return Err(usage_error("--nexus requires a mod id"));
                };
                let id = id.parse::<u64>().map_err(|_| {
                    usage_error("--nexus mod id must be an integer")
                })?;
                nexus = Some((domain, id));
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
            "--nexus" => {
                let Some(domain) = iter.next() else {
                    return Err(usage_error("--nexus requires a game domain"));
                };
                let Some(id) = iter.next() else {
                    return Err(usage_error("--nexus requires a mod id"));
                };
                let id = id.parse::<u64>().map_err(|_| {
                    usage_error("--nexus mod id must be an integer")
                })?;
                nexus = Some((domain, id));
            }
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
                    .map_err(|_| usage_error("--limit requires a positive integer"))?;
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
    let provider = nexus_domain
        .as_deref()
        .map(|domain| format!("nexus:{domain}"))
        .unwrap_or_else(|| "github".to_string());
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
            "provider": provider,
            "entries": entries,
        }))?;
        return Ok(());
    }
    println!(
        "{provider} results for `{query}`: {} (external candidates; not verified installable)",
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
                    .map_err(|_| usage_error("--limit needs a non-negative integer"))?;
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
    let _lock = acquire_run_lock(&game_root)?;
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
    let _lock = acquire_run_lock(&game_root)?;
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
        let changed = if package.current_files == package.recorded_files
        {
            String::new()
        }
        else
        {
            format!(
                ", changed: {} -> {} file(s)",
                package.recorded_files, package.current_files
            )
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
            "  {} [{}]{} {} -> {} ({} file(s){changed})",
            package.id, package.kind, missing, package.source, target, package.current_files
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

/// ` [apply: X]` for a recorded provider decision, empty otherwise.
fn apply_suffix(chosen: Option<&str>) -> String
{
    return chosen
        .map(|chosen| format!(" [apply: {chosen}]"))
        .unwrap_or_default();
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
/// Read-only Steam state for registered installs: app ids, library roots,
/// manifest names and workshop item counts. Steam owns this data; the manager
/// only reports it.
/// Read-only Special K state: the install folder, blacklist/whitelist counts
/// and which registered games are matched or have a local profile.
fn handle_special_k_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut root_override: Option<PathBuf> = None;
    let mut subcommand: Option<String> = None;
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
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if subcommand.is_some()
                {
                    return Err(usage_error("sk takes one subcommand: status or logs"));
                }
                subcommand = Some(other.to_string());
            }
        }
    }
    let subcommand = subcommand.unwrap_or_else(|| "status".to_string());
    if subcommand != "status" && subcommand != "logs"
    {
        return Err(usage_error("sk supports only `status` and `logs`"));
    }
    let roots: Vec<(String, PathBuf)> = load_instances()
        .into_iter()
        .filter(|instance| Path::new(&instance.root).is_dir())
        .map(|instance| (instance.id, PathBuf::from(&instance.root)))
        .collect();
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
    let app_id_from_selector = looks_like_app_id(selector).then(|| selector.to_string());
    if app_id.is_none()
    {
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
            print_json_report(&serde_json::json!({"restored": backup}))?;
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
        fs::create_dir_all(&game_root).expect("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("exe");
        let package = root.join("package");
        for (folder, file) in [("modloader/demo", "demo.txd"), ("Optional HD/modloader/demo", "demo_hd.txd")]
        {
            fs::create_dir_all(package.join(folder)).expect("package");
            fs::write(package.join(folder).join(file), b"texture").expect("payload");
        }
        let config = crate::prelude::state_directory(&game_root)
            .join("mods")
            .join(crate::prelude::package_id(&package))
            .join("mod.json");
        fs::create_dir_all(config.parent().expect("config dir")).expect("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"package","package":"x","included_options":["Optional HD"],"install_roots":[]}"#,
        )
        .expect("the mod's stored option choice");
        let proposed = crate::workspace::propose_deploy_operation(
            &game_root,
            &package,
            crate::workspace::OptionSelection::DeclaredOnly,
        )
        .expect("propose");
        let digest = proposed
            .operation
            .proposal
            .as_ref()
            .expect("proposal")
            .authorization_digest
            .clone();
        crate::workspace::authorize_operation(&game_root, &proposed.operation.id, &digest).expect("authorize");

        super::handle_install_command(vec![
            package.display().to_string(),
            "--permanent".to_string(),
            "--operation".to_string(),
            proposed.operation.id.clone(),
            "--game".to_string(),
            game_root.display().to_string(),
        ])
        .expect("install the authorized plan");

        let installed = crate::prelude::collect_files_recursive(&game_root.join("modloader")).unwrap_or_default();
        assert!(
            installed.iter().any(|file| file.file_name().is_some_and(|name| name == "demo_hd.txd")),
            "the authorized option is installed: {installed:?}"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn an_update_archive_is_matched_to_its_mod_whatever_the_id_spelling()
    {
        // Mod ids are normalised names (`skygfx`); `--archive SkyGFX=…` was
        // stored as typed, matched no item, and the update was reported as
        // skipped-unverified with the archive the user supplied unused.
        let archives = super::parse_archives(&["SkyGFX=C:/downloads/SkyGFX-4.2.zip".to_string()])
            .expect("parse");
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
        fs::create_dir_all(&inner).expect("create fixture");
        fs::write(inner.join("GTAIV.exe"), b"exe").expect("write fixture");
        let mut arguments = vec![
            "deploy".to_string(),
            "--game".to_string(),
            wrapper.display().to_string(),
            "--game".to_string(),
            r"D:\not-a-game".to_string(),
        ];
        super::normalize_game_flag_values(&mut arguments);
        assert_eq!(arguments[super::SECOND_ARGUMENT_INDEX], inner.display().to_string());
        assert_eq!(arguments[super::FOURTH_ARGUMENT_INDEX], r"D:\not-a-game", "a non-install is left as given");
        fs::remove_dir_all(&wrapper).expect("remove fixture");
    }

    /// Every top-level command the dispatcher accepts must have a help line, so
    /// a new verb cannot ship undiscoverable.
    const DISPATCH: &str = include_str!("part_01.rs");
    const USAGE: &str = include_str!("part_03.rs");

    fn dispatch_commands() -> Vec<&'static str>
    {
        let mut commands = Vec::new();
        for line in DISPATCH.lines()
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

    fn usage_labels() -> Vec<&'static str>
    {
        let mut labels = Vec::new();
        for line in USAGE.lines()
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
}
