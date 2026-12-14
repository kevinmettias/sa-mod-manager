//! `profile-ignore|skip|winner` and `step-choice|suggest`: a profile's recorded decisions about shared files and external steps.

use super::{Toggle, AppError, CliArguments, game_root_from_cli_arguments, set_profile_ignore_file, safe_name, ProfileModActivation, set_profile_skip_file, set_profile_winner, set_step_choice, clear_step_choice, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, suggest_step_choices, apply_step_suggestions};

pub(in crate::cli) fn handle_profile_ignore_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let ignore = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let file = cursor.required("file pattern")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_ignore_file(
        &game_root,
        &safe_name(&profile),
        &file,
        if ignore
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    );
}

pub(in crate::cli) fn handle_profile_skip_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let skip = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let file = cursor.required("file pattern")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_skip_file(
        &game_root,
        &safe_name(&profile),
        &file,
        if skip
        {
            ProfileModActivation::Enabled
        }
        else
        {
            ProfileModActivation::Disabled
        },
    );
}

pub(in crate::cli) fn handle_profile_winner_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let set = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = cursor.required("profile name")?;
    let pattern = cursor.required("destination pattern")?;
    let winner = if set {
        Some(cursor.required("winning mod id")?)
    } else {
        None
    };
    let game_root = game_root_from_cli_arguments(cursor)?;
    return set_profile_winner(
        &game_root,
        &safe_name(&profile),
        &pattern,
        winner.as_deref(),
    );
}

pub(in crate::cli) fn handle_step_choice_command(arguments: Vec<String>, toggle: Toggle) -> Result<(), AppError>
{
    let set = toggle.is_enabled();
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let target = cursor.required("archive::destination target")?;
    let mod_id = if set {
        Some(cursor.required("mod id")?)
    } else {
        None
    };
    let game_root = game_root_from_cli_arguments(cursor)?;
    if let Some(mod_id) = mod_id
    {
        let choice = set_step_choice(&game_root, &profile, &target, &mod_id)?;
        println!(
            "profile {profile}: apply {} for {}",
            choice.chosen.unwrap_or_default(),
            choice.target
        );
        return Ok(());
    }
    let removed = clear_step_choice(&game_root, &profile, &target)?;
    println!("profile {profile}: cleared step choice for {removed}");
    return Ok(());
}

/// Suggest (and optionally record) a decision for every shared external-tool
/// target that has none: the provider latest in load order, the same rule a
/// file copy keeps. Preview by default; `--apply` writes the decisions.
pub(in crate::cli) fn handle_step_suggest_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let profile = safe_name(&cursor.required("profile name")?);
    let mut json = false;
    let mut apply = false;
    let mut game_root = default_game_root_path();
    let mut rest = cursor.remaining().into_iter();
    while let Some(argument) = rest.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            GAME_FLAG => {
                let value = rest
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => return Err(usage_error(&format!("unexpected argument `{other}`"))),
        }
    }
    let report = suggest_step_choices(&game_root, &profile)?;
    if json
    {
        let applied = if apply
        {
            apply_step_suggestions(&game_root, &profile, &report.suggestions)?
        }
        else
        {
            0
        };
        let document = serde_json::json!({
            "profile": report.profile,
            "shared": report.shared,
            "undecided": report.undecided,
            "applied": applied,
            "suggestions": report.suggestions,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize step suggestions: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "profile {}: {} shared external-tool target(s), {} without a recorded decision",
        report.profile, report.shared, report.undecided
    );
    for suggestion in &report.suggestions
    {
        println!(
            "  {} -> {} (providers: {})",
            suggestion.target,
            suggestion.suggested,
            suggestion.providers.join(", ")
        );
    }
    if apply
    {
        let applied = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
        println!("applied {applied} decision(s)");
    }
    else if report.undecided > 0
    {
        println!("rerun with --apply to record these decisions");
    }
    return Ok(());
}
