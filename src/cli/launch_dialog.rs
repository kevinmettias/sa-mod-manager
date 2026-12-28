//! `launch-dialog`: the launch choice and error windows the Steam launch shim opens, drawn in the manager's style.

use std::io::Read;
use crate::prelude::{AppError, PathBuf};
use crate::ui::{LaunchChoiceRequest, LaunchErrorReport, run_launch_choice, run_launch_error};
use super::usage_error;

/// The two windows: `choose` prints the word for the choice made (nothing when
/// the window was closed without one), `error` shows the message read from
/// standard input until the window is closed.
pub(super) fn handle_launch_dialog_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut words = arguments.into_iter();
    let action = words.next().unwrap_or_default();
    let options = launch_dialog_options_from_arguments(words.collect())?;
    return match action.as_str()
    {
        "choose" =>
        {
            let choice = run_launch_choice(LaunchChoiceRequest {
                game_name: options.game_name,
                game_root: options.game_root,
                profile: options.profile,
                is_run_pending: options.is_run_pending,
            })?;
            if let Some(choice) = choice
            {
                println!("{}", choice.word());
            }
            Ok(())
        }
        "error" =>
        {
            let mut message = String::new();
            std::io::stdin().read_to_string(&mut message)?;
            run_launch_error(LaunchErrorReport {
                game_name: options.game_name,
                game_root: options.game_root,
                title: options.title.unwrap_or_else(|| "The launch failed".to_string()),
                message,
                log_folder: crate::logging::shared_log_directory(),
            })
        }
        _ => Err(usage_error(LAUNCH_DIALOG_USAGE)),
    };
}

const LAUNCH_DIALOG_USAGE: &str =
    "usage: launch-dialog choose --name <game> [--game <folder>] [--profile <name>] [--run-pending] | launch-dialog error --name <game> [--game <folder>] --title <text> (message on stdin)";

/// The options both windows take.
struct LaunchDialogOptions
{
    game_name: String,
    game_root: Option<PathBuf>,
    profile: Option<String>,
    title: Option<String>,
    is_run_pending: bool,
}

fn launch_dialog_options_from_arguments(arguments: Vec<String>) -> Result<LaunchDialogOptions, AppError>
{
    let mut game_name = None;
    let mut game_root = None;
    let mut profile = None;
    let mut title = None;
    let mut is_run_pending = false;
    let mut words = arguments.into_iter();
    while let Some(word) = words.next()
    {
        match word.as_str()
        {
            "--name" => game_name = words.next(),
            "--game" => game_root = words.next().map(PathBuf::from),
            "--profile" => profile = words.next(),
            "--title" => title = words.next(),
            "--run-pending" => is_run_pending = true,
            _ => return Err(usage_error(LAUNCH_DIALOG_USAGE)),
        }
    }
    return Ok(LaunchDialogOptions {
        game_name: game_name.ok_or_else(|| usage_error(LAUNCH_DIALOG_USAGE))?,
        game_root,
        profile,
        title,
        is_run_pending,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_options_the_shim_passes_are_read()
    {
        let full = split_into_arguments("--name SR2 --game D:/Games/SR2 --profile Full --run-pending");
        let nameless = split_into_arguments("--profile Full");
        let unknown = split_into_arguments("--name SR2 --bogus");

        let options = launch_dialog_options_from_arguments(full).expect("the shim's options parse");

        assert_eq!(options.game_name, "SR2");
        assert_eq!(options.game_root, Some(PathBuf::from("D:/Games/SR2")));
        assert_eq!(options.profile.as_deref(), Some("Full"));
        assert!(options.is_run_pending);
        assert!(launch_dialog_options_from_arguments(nameless).is_err(), "the game name is required");
        assert!(launch_dialog_options_from_arguments(unknown).is_err());
    }

    fn split_into_arguments(text: &str) -> Vec<String>
    {
        return text.split(' ').map(str::to_string).collect();
    }
}
