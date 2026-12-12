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
