//! `wrap export`: package an imported mod as a .wrap with its install roots.

use crate::prelude::{AppError, export_wrap, PathBuf};
use super::{usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH};

pub(super) fn handle_wrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("wrap needs a subcommand; try `wrap export <mod-id>`"))?;
    if subcommand != "export"
    {
        return Err(usage_error(&format!(
            "unknown wrap subcommand `{subcommand}`; expected export"
        )));
    }
    let mut id: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output requires a path"))?,
                ));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("wrap export takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("wrap export needs a mod id"))?;
    let path = export_wrap(&game_root, &id, output.as_deref())?;
    println!("wrap: {}", path.display());
    return Ok(());
}
