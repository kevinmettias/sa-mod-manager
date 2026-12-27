//! `baseline create|diff`: snapshot or verify the vanilla game files.

use crate::prelude::{AppError, create_baseline, diff_baseline, Path, PathBuf};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, OutputMode};

pub(super) fn handle_baseline_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .unwrap_or_else(|| "diff".to_string());
    let mut json = false;
    let mut game_root = default_game_root_path();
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
            other => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
        }
    }
    return match subcommand.as_str()
    {
        "create" => {
            let (path, count) = create_baseline(&game_root)?;
            println!("baseline: {} ({count} file(s))", path.display());
            Ok(())
        }
        "diff" => print_baseline_diff(&game_root, OutputMode::from_json(json)),

        other => Err(usage_error(&format!(
            "unknown baseline subcommand `{other}`; expected create or diff"
        ))),
    };
}

/// Print the current baseline difference, as JSON or a human list.
pub(super) fn print_baseline_diff(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{

    let Some(diff) = diff_baseline(game_root)? else {
        println!("no baseline yet; run `baseline create`");
        return Ok(());
    };
    if json.is_json()
    {
        let text = serde_json::to_string_pretty(&diff)
            .map_err(|err| AppError::Tool(format!("serialize baseline diff: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "baseline {} file(s), {} unchanged, {} changed, {} missing",
        diff.baseline_files,
        diff.unchanged,
        diff.changed.len(),
        diff.missing.len()
    );
    for path in &diff.changed
    {
        println!("  changed {path}");
    }
    for path in &diff.missing
    {
        println!("  missing {path}");
    }
    return Ok(());

}
