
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
        "inspect" => handle_preset_inspect(&positional, OutputMode::from_json(json)),
        "diff" => handle_preset_diff(&positional, OutputMode::from_json(json)),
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

fn handle_preset_inspect(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    let path = positional
        .first()
        .ok_or_else(|| usage_error("preset inspect needs a file"))?;
    let entries = inspect_preset(Path::new(path))?;
    if json.is_json()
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

fn handle_preset_diff(positional: &[String], json: OutputMode) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset diff needs <base> and <overlay> files"));
    }
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let differences = diff_presets(&base_text, &overlay);
    if json.is_json()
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

struct PresetExportRequest
{
    output: Option<PathBuf>,
    target: Option<String>,
    only: Vec<String>,
    dry_run: bool,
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

fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
    {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    }
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base = read_preset_document(Path::new(&positional[0]))?;
    let overlay = inspect_preset(Path::new(&positional[1]))?;
    let mixed = mix_presets(&base.text, &overlay, &request.only);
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
    let content = encode_text_strict(&mixed.text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    println!("wrote: {}", output.display());
    return Ok(());
}

struct PresetMixRequest
{
    output: Option<PathBuf>,
    only: Vec<String>,
    dry_run: bool,
    save_plan: Option<PathBuf>,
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
    let base = read_preset_document(Path::new(base_path))?;
    let picks = read_preset_mix_plan(&plan_path)?;
    let mut inputs: Vec<&Path> = vec![Path::new(base_path), plan_path.as_path()];
    inputs.extend(picks.iter().map(|pick| Path::new(&pick.from)));
    refuse_output_over_input(&output, &inputs)?;
    let (mixed_text, reports) = mix_preset_plan(&base.text, &picks)?;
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
    let content = encode_text_strict(&mixed_text, base.encoding).map_err(|detail| {
        AppError::Usage(format!("cannot write {}: {detail}", output.display()))
    })?;
    write_bytes_atomic(&output, &content)?;
    if !request.json
    {
        println!("wrote: {}", output.display());
    }
    return Ok(());
}

struct PresetMixPlanRequest
{
    plan: Option<PathBuf>,
    output: Option<PathBuf>,
    dry_run: bool,
    json: bool,
}

fn handle_preset_export(
    positional: &[String],
    request: PresetExportRequest,
) -> Result<(), AppError>
{
    if positional.len() < MIN_POSITIONALS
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
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base_text = read_preset_document(Path::new(&positional[0]))?.text;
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

/// Refuse an output that is one of the command's own input files, in any
/// spelling. A mix written over its base replaced the player's original
/// preset with no backup, and one written over its overlay lost every
/// setting the mix did not pick: a derived file goes to a new path.
fn refuse_output_over_input(output: &Path, inputs: &[&Path]) -> Result<(), AppError>
{
    // A file that does not exist yet is no input; the real path of one that
    // does names it in every spelling, case and link included.
    let Ok(output_file) = fs::canonicalize(output) else {
        return Ok(());
    };
    let Some(input) = inputs
        .iter()
        .find(|input| fs::canonicalize(input).is_ok_and(|input_file| input_file == output_file))
    else
    {
        return Ok(());
    };
    return Err(usage_error(&format!(
        "--output {} is the input {}; write the result to a new file",
        output.display(),
        input.display()
    )));
}
