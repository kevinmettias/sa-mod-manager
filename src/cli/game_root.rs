//! The `--game` flag and how a command resolves the game folder it works on.

use crate::prelude::{AppError, Path, PathBuf};
use super::{CliArguments, usage_error};

pub(super) const GAME_FLAG: &str = "--game";

pub(super) const GAME_FLAG_REQUIRES_PATH: &str = "--game requires a path";

/// The folder given after `--game` where a command takes the flag to choose
/// whose package reads a file. The value was resolved and checked on the way in.
pub(super) fn game_flag_value(value: Option<String>) -> Result<PathBuf, AppError>
{
    return value
        .map(PathBuf::from)
        .ok_or_else(|| return usage_error(GAME_FLAG_REQUIRES_PATH));
}

/// Like [`optional_game_root_from_raw_arguments`], but returns `None` when the
/// user gave no folder, so the UI can fall back to the last-used folder rather
/// than always forcing the compiled default.
// ambiguity-entry: CLI explicit desktop game root
pub(super) fn optional_explicit_game_root_from_arguments(arguments: Vec<String>) -> Result<Option<PathBuf>, AppError>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG =>
        {
            match cursor.next_optional()
            {
                Some(path) => checked_game_root(PathBuf::from(path)).map(Some),
                None => Ok(None),
            }
        }
        Some(path) => existing_game_root(&path).map(Some),
        None => Ok(None),
    };
}

// ambiguity-guard: checked_game_root
// ambiguity-entry: CLI checked game root
fn checked_game_root(root: PathBuf) -> Result<PathBuf, AppError>
{
    crate::game::ensure_unambiguous_root(&root)?;
    return Ok(root);
}

/// A game folder the user typed, resolved to the install's own root. One that
/// does not exist is a typo, not a new game: a command made it, with a state
/// folder and records no game reads.
// ambiguity-guard: existing_game_root
// ambiguity-entry: CLI typed game root
pub(super) fn existing_game_root(typed: &str) -> Result<PathBuf, AppError>
{
    let root = crate::game::install_root_for(Path::new(typed));
    if !root.is_dir()
    {
        return Err(AppError::Usage(format!("game folder not found: {}", root.display())));
    }
    crate::game::ensure_unambiguous_root(&root)?;
    return Ok(root);
}

pub(super) fn optional_game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    return optional_game_root_from_raw_arguments(remaining_arguments);
}

pub(super) fn game_root_from_cli_arguments(cursor: CliArguments) -> Result<PathBuf, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_game_root_from_arguments(remaining_arguments, fallback_game_root);
}

/// The game folder a command takes with or without `--game`. A `--game` value
/// was already resolved and checked on the way in; a folder given bare is
/// resolved and checked here the same way.
// ambiguity-entry: CLI optional raw game root
pub(super) fn optional_game_root_from_raw_arguments(arguments: Vec<String>) -> Result<PathBuf, AppError>
{
    let mut cursor = CliArguments::new(arguments);
    return match cursor.next_optional()
    {
        Some(flag) if flag == GAME_FLAG =>
        {
            let root = cursor
                .next_optional()
                .map(PathBuf::from)
                .unwrap_or_else(default_game_root_path);
            checked_game_root(root)
        }
        Some(path) => existing_game_root(&path),
        None => checked_game_root(default_game_root_path()),
    };
}

pub(super) fn default_game_root_path() -> PathBuf
{
    return crate::settings::default_game_root();
}

// ambiguity-entry: CLI game root arguments
pub(super) fn parse_game_root_from_arguments(
    args: Vec<String>,
    fallback: PathBuf,
) -> Result<PathBuf, AppError>
{
    let mut game_root = fallback;
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next()
    {
        match arg.as_str()
        {
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other => {
                let message = format!("unexpected argument `{other}`");
                return Err(AppError::CommandLine(message));
            }
        }
    }
    return checked_game_root(game_root);
}
