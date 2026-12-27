//! The package options install, import and staging commands share: game, profile, include/exclude roots and manifest.

use crate::prelude::{AppError, BTreeSet, CommandOptions, normalize_path, PathBuf, safe_name};
use super::{CliArguments, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME, usage_error};

pub(super) const INCLUDE_FLAG: &str = "--include";

pub(super) const EXCLUDE_FLAG: &str = "--exclude";

pub(super) const MANIFEST_FLAG: &str = "--manifest";

pub(super) const INCLUDE_FLAG_REQUIRES_SOURCE_ROOT: &str = "--include requires a source root";

pub(super) const EXCLUDE_FLAG_REQUIRES_SOURCE_ROOT: &str = "--exclude requires a source root";

pub(super) fn options_from_cli_arguments(cursor: CliArguments) -> Result<CommandOptions, AppError>
{
    let remaining_arguments = cursor.remaining();
    let fallback_game_root = default_game_root_path();
    return parse_options_from_arguments(remaining_arguments, fallback_game_root);
}

pub(super) fn parse_options_from_arguments(
    args: Vec<String>,
    fallback_game_root: PathBuf,
) -> Result<CommandOptions, AppError>
{
    let mut options = CommandOptions {
        game_root: fallback_game_root,
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next()
    {
        apply_option_argument(&mut options, &mut iter, &arg)?;
    }

    return Ok(options);
}

pub(super) fn apply_option_argument(
    options: &mut CommandOptions,
    iter: &mut impl Iterator<Item = String>,
    arg: &str,
) -> Result<(), AppError>
{
    match arg
    {
        GAME_FLAG => {
            let value = next_option_value(iter, GAME_FLAG_REQUIRES_PATH)?;
            options.game_root = PathBuf::from(value);
        }
        PROFILE_FLAG => {
            let value = next_option_value(iter, PROFILE_FLAG_REQUIRES_NAME)?;
            options.profile = safe_name(&value);
        }
        INCLUDE_FLAG => {
            let value = next_option_value(iter, INCLUDE_FLAG_REQUIRES_SOURCE_ROOT)?;
            let source_root = normalize_path(&value);
            options.includes.insert(source_root);
        }
        EXCLUDE_FLAG => {
            let value = next_option_value(iter, EXCLUDE_FLAG_REQUIRES_SOURCE_ROOT)?;
            let source_root = normalize_path(&value);
            options.excludes.insert(source_root);
        }
        MANIFEST_FLAG => options.write_manifest = true,
        other => {
            let message = format!("unexpected argument `{other}`");
            return Err(AppError::CommandLine(message));
        }
    }
    return Ok(());
}

pub(super) fn next_option_value(
    iter: &mut impl Iterator<Item = String>,
    missing_message: &str,
) -> Result<String, AppError>
{
    return match iter.next()
    {
        Some(value) => Ok(value),
        None => Err(usage_error(missing_message)),
    };
}
