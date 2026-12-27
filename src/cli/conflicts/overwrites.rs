//! `overwrites`: each mod's effective overwrite state.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, read_active_profile, collect_overwrite_states, print_json_report};

pub(in crate::cli) fn handle_overwrites_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("overwrites takes at most one profile"));
                }
                profile = Some(other.to_string());
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let states = collect_overwrite_states(&game_root, &profile)?;
    if json
    {
        print_json_report(&states)?;
        return Ok(());
    }
    println!("overwrites for {profile}:");
    for (id, state) in &states
    {
        if !state.overwrites_others && !state.overwritten
        {
            continue;
        }
        let direction = if state.both
        {
            "both"
        }
        else if state.overwrites_others
        {
            "overrides"
        }
        else
        {
            "overridden"
        };
        let extent = if state.full
        {
            "full"
        }
        else if state.partial
        {
            "partial"
        }
        else
        {
            "clean"
        };
        println!(
            "  {}: wins={} losses={} undecided={} provided={} [{direction}, {extent}]",
            id,
            state.wins,
            state.losses,
            state.undecided,
            state.provided
        );
        for example in &state.win_examples
        {
            println!("    wins: {example}");
        }
        for example in &state.loss_examples
        {
            println!("    loses: {example}");
        }
    }
    return Ok(());
}
