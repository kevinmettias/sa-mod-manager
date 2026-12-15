//! `preset mix` and `preset mix-plan`: combine presets, or plan the combination.

use super::{refuse_output_over_input, AppError, MIN_POSITIONALS, usage_error, read_preset_document, Path, inspect_preset, mix_presets, PresetMixPlanPick, preset_mix_plan_document, write_text_atomic, encode_text_strict, write_bytes_atomic, PathBuf, read_preset_mix_plan, mix_preset_plan};

pub(in crate::cli) fn handle_preset_mix(
    positional: &[String],
    request: PresetMixRequest,
) -> Result<(), AppError>
{
    let [base_path, overlay_path, ..] = positional else {
        return Err(usage_error("preset mix needs <base> and <overlay> files"));
    };
    let Some(output) = request.output else {
        return Err(usage_error("preset mix needs --output <file> (or --dry-run)"));
    };
    let inputs: Vec<&Path> = positional.iter().take(MIN_POSITIONALS).map(Path::new).collect();
    refuse_output_over_input(&output, &inputs)?;
    let base = read_preset_document(Path::new(base_path))?;
    let overlay = inspect_preset(Path::new(overlay_path))?;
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
            from: overlay_path.clone(),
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

pub(in crate::cli) struct PresetMixRequest
{
    pub(in crate::cli) output: Option<PathBuf>,
    pub(in crate::cli) only: Vec<String>,
    pub(in crate::cli) dry_run: bool,
    pub(in crate::cli) save_plan: Option<PathBuf>,
}

pub(in crate::cli) fn handle_preset_mix_plan(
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
                index.saturating_add(1),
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

pub(in crate::cli) struct PresetMixPlanRequest
{
    pub(in crate::cli) plan: Option<PathBuf>,
    pub(in crate::cli) output: Option<PathBuf>,
    pub(in crate::cli) dry_run: bool,
    pub(in crate::cli) json: bool,
}
