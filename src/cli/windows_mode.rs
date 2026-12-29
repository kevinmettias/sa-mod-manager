//! `windows-mode`: the compatibility modes that Windows runs the programs of a game in, and taking them away.

use crate::game_launch::{compatibility_modes, compatibility_modes_taken_away, put_compatibility_modes_back, take_compatibility_mode_away};
use crate::prelude::{AppError, PathBuf};
use crate::workspace::active_environment_root;
use super::{GAME_FLAG, GAME_FLAG_REQUIRES_PATH, default_game_root_path, print_json_report, usage_error};

/// `windows-mode [status|clear|restore] [--json] [--game]`.
pub(super) fn handle_windows_mode_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut action = "status".to_string();
    let mut json = false;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "status" | "clear" | "restore" => action = argument,
            "--json" => json = true,
            GAME_FLAG => game_root = Some(PathBuf::from(iter.next().ok_or_else(|| return usage_error(GAME_FLAG_REQUIRES_PATH))?)),
            other => return Err(AppError::CommandLine(format!("unexpected argument `{other}`"))),
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if action == "restore"
    {
        let programs = put_compatibility_modes_back(&game_root)?;
        programs.iter().for_each(|program| println!("{} has its compatibility mode again", program.display()));
        if programs.is_empty()
        {
            println!("nothing was taken away");
        }
        return Ok(());
    }
    let modes = compatibility_modes(&game_root, &active_environment_root(&game_root));
    if action == "clear"
    {
        for mode in modes.iter().filter(|mode| return mode.is_by_windows)
        {
            match take_compatibility_mode_away(&game_root, mode)
            {
                Ok(()) => println!("{} runs without {} from now on; `windows-mode restore` puts it back", mode.program.display(), mode.modes.join(", ")),
                Err(why) => println!("{why}"),
            }
        }
        if !modes.iter().any(|mode| return mode.is_by_windows)
        {
            println!("Windows has put no program of the game into a compatibility mode");
        }
        return Ok(());
    }
    if json
    {
        return print_json_report(&serde_json::json!({ "modes": modes, "taken_away": compatibility_modes_taken_away(&game_root) }));
    }
    for mode in &modes
    {
        println!("{}: {}; {}{}", mode.program.display(), mode.modes.join(", "), mode.who_set_it(), if mode.is_for_everybody { ", for everybody" } else { "" });
    }
    if modes.is_empty()
    {
        println!("no program of the game runs in a compatibility mode");
    }
    else if modes.iter().any(|mode| return mode.is_by_windows && !mode.is_for_everybody)
    {
        println!("`windows-mode clear` takes away what Windows chose");
    }
    return Ok(());
}
