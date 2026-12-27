//! `launch-check`: validate a game launch through package-declared plugins.
//!
//! The Steam launch shim's unmodded choice starts the game from its own small
//! binary; it asks the manager for this check first so package launch policies
//! are not bypassed by the shim. A game whose package is missing has no policy
//! left to keep: the unmodded game still starts, with a warning.

use crate::prelude::{AppError, PathBuf};
use crate::workspace::package_problems::collect_package_problems;
use super::{default_game_root_path, usage_error};

pub(super) fn handle_launch_check_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root: Option<PathBuf> = None;
    let mut executable: Option<PathBuf> = None;
    let mut variant: Option<String> = None;
    let mut launcher: Option<String> = None;
    let mut game_arguments: Vec<String> = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--" =>
            {
                game_arguments.extend(iter.by_ref());
                break;
            }
            "--game" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--game needs a path"))?;
                game_root = Some(PathBuf::from(value));
            }
            "--executable" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--executable needs a path"))?;
                executable = Some(PathBuf::from(value));
            }
            "--variant" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--variant needs an id"))?;
                variant = Some(value);
            }
            "--launcher" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--launcher needs a name"))?;
                launcher = Some(value);
            }
            other =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let Some(executable) = executable else
    {
        return Err(usage_error("launch-check needs --executable <path>"));
    };
    let executable = if executable.is_absolute()
    {
        executable
    }
    else
    {
        game_root.join(executable)
    };
    if !crate::game::game_root_is_recognized(&game_root)
    {
        for problem in collect_package_problems(std::slice::from_ref(&game_root))
        {
            eprintln!("launch warning: {}", problem.line());
        }
    }
    crate::game_launch::validate_launch(
        &game_root,
        &executable,
        variant.as_deref(),
        launcher.as_deref(),
        &game_arguments,
    )?;
    return Ok(());
}
