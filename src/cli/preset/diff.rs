//! `preset diff` and `preset diff-profile`: a preset's differences from another preset or a profile.

use super::{OutputMode, AppError, MIN_POSITIONALS, usage_error, read_preset_document, Path, inspect_preset, diff_presets, diff_profile_preset, PresetProfileDiffRequest};

pub(in crate::cli) fn handle_preset_diff(positional: &[String], json: OutputMode) -> Result<(), AppError>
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

pub(in crate::cli) fn print_preset_differences(differences: &[crate::planning::PresetDifference])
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

pub(in crate::cli) struct PresetProfileRequest<'a>
{
    pub(in crate::cli) game_root: &'a Path,
    pub(in crate::cli) profile: &'a str,
    pub(in crate::cli) target: Option<String>,
    pub(in crate::cli) overlay_from: Option<String>,
    pub(in crate::cli) json: bool,
}

pub(in crate::cli) fn handle_preset_diff_profile(request: PresetProfileRequest<'_>) -> Result<(), AppError>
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
