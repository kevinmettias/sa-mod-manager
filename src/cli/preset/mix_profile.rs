//! `preset mix-profile`: mix presets into a profile, writing and reporting the plan.

use super::{Path, AppError, usage_error, read_preset_mix_plan, mix_profile_preset_plan, MixProfilePresetPlanRequest, mix_profile_preset, MixProfilePresetRequest, PresetMixPlanPick, preset_mix_plan_document, write_text_atomic, PresetProfileMixPlan};

pub(in crate::cli) struct PresetProfileMixRequest<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) profile: &'a str,
    pub(in crate::cli) target: Option<String>,
    pub(in crate::cli) overlay_from: Option<String>,
    pub(in crate::cli) only: &'a [String],
    pub(in crate::cli) plan: Option<&'a Path>,
    pub(in crate::cli) save_plan: Option<&'a Path>,
    pub(in crate::cli) dry_run: bool,
    pub(in crate::cli) json: bool,
}

pub(in crate::cli) fn handle_preset_mix_profile(request: PresetProfileMixRequest<'_>) -> Result<(), AppError>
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

pub(in crate::cli) fn write_profile_mix_plan(path: &Path, picks: &[PresetMixPlanPick]) -> Result<(), AppError>
{
    let document = preset_mix_plan_document(picks);
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize preset mix plan: {err}")))?;
    write_text_atomic(path, &format!("{text}\n"))?;
    println!("plan: {}", path.display());
    return Ok(());
}

pub(in crate::cli) fn report_preset_profile_mix_plan(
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
            index.saturating_add(1),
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
