fn handle_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("preset needs a subcommand: inspect or mix"))?;
    let mut json = false;
    let mut dry_run = false;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut overlay_from: Option<String> = None;
    let mut plan: Option<PathBuf> = None;
    let mut save_plan: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut only: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--output" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--target" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--target needs a game-relative path"))?;
                target = Some(value);
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                overlay_from = Some(value);
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a path"))?;
                plan = Some(PathBuf::from(value));
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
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
            "--only" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--only needs a selector"))?;
                only.push(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "inspect" => handle_preset_inspect(&positional, json),
        "diff" => handle_preset_diff(&positional, json),
        "mix" => handle_preset_mix(
            &positional,
            PresetMixRequest {
                output,
                only,
                dry_run,
                save_plan,
            },
        ),
        "mix-plan" => handle_preset_mix_plan(
            &positional,
            PresetMixPlanRequest {
                plan,
                output,
                dry_run,
                json,
            },
        ),
        "export-patches" => handle_preset_export(
            &positional,
            PresetExportRequest {
                output,
                target,
                only,
                dry_run,
            },
        ),
        "diff-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_diff_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                json,
            })
        }
        "mix-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_mix_profile(PresetProfileMixRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                plan: plan.as_deref(),
                save_plan: save_plan.as_deref(),
                dry_run,
                json,
            })
        }
        other => Err(AppError::Usage(format!(
            "unknown preset subcommand `{other}`; expected inspect, diff, mix, export-patches or mix-profile"
        ))),
    };
}

fn handle_preset_diff(positional: &[String], json: bool) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error("preset diff needs <base> and <overlay> files"));
    }
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let differences = diff_presets(&base_text, &overlay);
    if json
    {
        let text = serde_json::to_string_pretty(&differences)
            .map_err(|err| AppError::Tool(format!("serialize preset diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if differences.is_empty()
    {
        println!("no differences");
        return Ok(());
    }
    print_preset_differences(&differences);
    return Ok(());
}

fn print_preset_differences(differences: &[crate::planning::PresetDifference])
{
    for difference in differences
    {
        let label = difference
            .section
            .as_deref()
            .map(|section| format!("[{section}] {}", difference.key))
            .unwrap_or_else(|| difference.key.clone());
        match (&difference.base, &difference.overlay)
        {
            (Some(base), Some(overlay)) => println!(
                "{label}: base={} (line {}) overlay={} (line {})",
                base.value, base.line, overlay.value, overlay.line
            ),
            (Some(base), None) => {
                println!(
                    "{label}: base={} (line {}) (only in base)",
                    base.value, base.line
                );
            }
            (None, Some(overlay)) => println!(
                "{label}: overlay={} (line {}) (only in overlay)",
                overlay.value, overlay.line
            ),
            (None, None) => {}
        }
    }
}

struct PresetExportRequest
{
    output: Option<PathBuf>,
    target: Option<String>,
    only: Vec<String>,
    dry_run: bool,
}

fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error(
            "preset export-patches needs <base> and <overlay> files",
        ));
    }
    let Some(target) = request.target else {
        return Err(usage_error(
            "preset export-patches needs --target <game-relative path>",
        ));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset export-patches needs --output <file>"));
    };
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let document = preset_patch_document(&base_text, &overlay, &request.only, &target)?;
    let operations = document
        .get("patches")
        .and_then(|patches| patches.get(&target))
        .and_then(serde_json::Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    println!("operations: {operations}");
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset patches: {err}")))?;
    write_text_atomic(&output, &format!("{text}\n"))?;
    println!("wrote: {}", output.display());
    return Ok(());
}

fn handle_preset_inspect(positional: &[String], json: bool) -> Result<(), AppError>
{
    let path = positional
        .first()
        .ok_or_else(|| usage_error("preset inspect needs a file"))?;
    let entries = inspect_preset(Path::new(path))?;
    if json
    {
        let text = serde_json::to_string_pretty(&entries)
            .map_err(|err| AppError::Tool(format!("serialize preset: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    for entry in &entries
    {
        let section = entry
            .section
            .as_deref()
            .map(|section| format!("[{section}] "))
            .unwrap_or_default();
        println!("{section}{} = {} (line {})", entry.key, entry.value, entry.line);
    }
    return Ok(());
}

struct PresetMixRequest
{
    output: Option<PathBuf>,
    only: Vec<String>,
    dry_run: bool,
    save_plan: Option<PathBuf>,
}

fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    if positional.len() < 2
    {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    }
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let base_text = read_capped(Path::new(&positional[0]), MAX_CONTROL_FILE_BYTES)?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let mixed = mix_presets(&base_text, &overlay, &request.only);
    println!("applied: {}", mixed.applied);
    for key in &mixed.unmatched_keys
    {
        println!("unmatched key: {key}");
    }
    for selector in &mixed.unmatched_selectors
    {
        println!("selector matched nothing: {selector}");
    }
    if let Some(plan_path) = &request.save_plan
    {
        let picks = vec![PresetMixPlanPick {
            from: positional[1].clone(),
            only: request.only.clone(),
        }];
        let document = preset_mix_plan_document(&picks);
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        write_text_atomic(plan_path, &format!("{text}\n"))?;
        println!("plan: {}", plan_path.display());
    }
    if request.dry_run
    {
        println!("dry run: would write {}", output.display());
        return Ok(());
    }
    write_text_atomic(&output, &mixed.text)?;
    println!("wrote: {}", output.display());
    return Ok(());
}

struct PresetMixPlanRequest
{
    plan: Option<PathBuf>,
    output: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_mix_plan(
    positional: &[String],
    request: PresetMixPlanRequest,
) -> Result<(), AppError>
{
    let Some(base_path) = positional.first() else {
        return Err(usage_error("preset mix-plan needs a <base> file"));
    };
    let Some(plan_path) = request.plan else {
        return Err(usage_error("preset mix-plan needs --plan <file>"));
    };
    let Some(output) = request.output else {
        return Err(usage_error(
            "preset mix-plan needs --output <file> (or --dry-run)",
        ));
    };
    let base_text = read_capped(Path::new(base_path), MAX_CONTROL_FILE_BYTES)?;
    let picks = read_preset_mix_plan(&plan_path)?;
    let (mixed_text, reports) = mix_preset_plan(&base_text, &picks)?;
    let applied: usize = reports.iter().map(|report| report.applied).sum();
    if request.json
    {
        let document = serde_json::json!({
            "base": base_path,
            "output": output.display().to_string(),
            "applied": applied,
            "picks": reports,
        });
        let report_text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
        println!("{report_text}");
    }
    else
    {
        println!("applied: {applied}");
        for (index, report) in reports.iter().enumerate()
        {
            println!(
                "pick {}: {} applied {}",
                index + 1,
                report.source,
                report.applied
            );
            for key in &report.unmatched_keys
            {
                println!("  unmatched key: {key}");
            }
            for selector in &report.unmatched_selectors
            {
                println!("  selector matched nothing: {selector}");
            }
        }
    }
    if request.dry_run
    {
        if !request.json
        {
            println!("dry run: would write {}", output.display());
        }
        return Ok(());
    }
    write_text_atomic(&output, &mixed_text)?;
    if !request.json
    {
        println!("wrote: {}", output.display());
    }
    return Ok(());
}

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
    for path in paths.iter().take(20)
    {
        println!("      {label}: {path}");
    }
    if paths.len() > 20
    {
        println!("      {label}: … and {} more", paths.len() - 20);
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
    import_package_with_options(output, &import_options, false, false)?;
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
        return special_k_logs_report(json, &special_k_root, &instances);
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
        "workshop" =>
        {
            let Some(selector) = selector else
            {
                return Err(usage_error(
                    "steam workshop needs an app id or registered instance id",
                ));
            };
            steam_workshop_report(json, &selector, library.as_deref())
        }
        _ => Err(usage_error("steam supports `status` and `workshop`")),
    };
}

#[cfg(test)]
mod usage_coverage_tests
{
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
