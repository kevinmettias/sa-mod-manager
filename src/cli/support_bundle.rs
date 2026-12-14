//! `support-bundle`: write a read-only diagnosis bundle.

use crate::prelude::{AppError, PathBuf, write_support_bundle};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

/// Write a read-only support bundle: state, doctor, environment, log tail.
pub(super) fn handle_support_bundle_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut output: Option<PathBuf> = None;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a folder"))?;
                output = Some(PathBuf::from(value));
            }
            GAME_FLAG =>
            {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other => return Err(usage_error(&format!("unexpected argument `{other}`"))),
        }
    }
    let Some(output) = output
    else
    {
        return Err(usage_error("support-bundle needs --output <folder>"));
    };
    let report = write_support_bundle(&game_root, &output)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize support bundle: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("support bundle: {}", report.output);
    for file in &report.files
    {
        println!("  {file}");
    }
    return Ok(());
}
