//! Options read anywhere on the command line before dispatch: verbosity, config, 7-Zip, mod roots, install, variant, launcher, archive passwords, the `--game` value normalization and the verbatim `--` tail.

use crate::prelude::{AppError, PathBuf};
use super::{GAME_FLAG, existing_game_root};

/// Verbosity steps are two levels.
pub(super) const VERBOSE_STEP: i32 = 2;

pub(super) const CONFIG_FLAG: &str = "--config";

pub(super) const SEVEN_ZIP_FLAG: &str = "--7z";

pub(super) const MOD_ROOTS_FLAG: &str = "--mod-roots";

pub(super) const INSTALL_FLAG: &str = "--install";

pub(super) const VARIANT_FLAG: &str = "--variant";

pub(super) const LAUNCHER_FLAG: &str = "--launcher";

pub(super) const PASSWORD_FLAG: &str = "--password";

pub(super) const PASSWORD_FILE_FLAG: &str = "--password-file";

pub(super) const PASSWORD_ENV_FLAG: &str = "--password-env";

pub(super) const VERBOSE_FLAG: &str = "--verbose";

pub(super) const VERBOSE_SHORT_FLAG: &str = "-v";

pub(super) const TRACE_SHORT_FLAG: &str = "-vv";

pub(super) const QUIET_FLAG: &str = "--quiet";

pub(super) const QUIET_SHORT_FLAG: &str = "-q";

pub(super) const ERROR_SHORT_FLAG: &str = "-qq";

/// Rewrite the value of every `--game <path>` to the install's own root, so a
/// wrapper folder (Steam's GTA IV CE) names the folder the game runs from no
/// matter which command parses the flag.
// ambiguity-entry: CLI global game flag
pub(super) fn normalize_game_flag_arguments(arguments: &mut [String]) -> Result<(), AppError>
{
    let mut words = arguments.iter_mut();
    while let Some(word) = words.next()
    {
        if word.as_str() != GAME_FLAG
        {
            continue;
        }
        // The value is consumed with its flag, so it is never read as a flag.
        let Some(value) = words.next() else
        {
            break;
        };
        let given = PathBuf::from(value.as_str());
        let root = existing_game_root(value.as_str())?;
        if root != given
        {
            *value = root.display().to_string();
        }
    }
    return Ok(());
}

/// Remove global `--verbose`/`--quiet` flags (usable anywhere on the line) and
/// resolve them to a console log level. Each `-v` raises verbosity, each `-q`
/// lowers it.
pub(super) fn extract_verbosity_from_arguments(arguments: &mut Vec<String>) -> Option<crate::logging::Level>
{
    use crate::logging::Level;
    let mut verbosity: i32 = 0;
    let mut saw_flag = false;
    arguments.retain(|arg| match arg.as_str() {
        VERBOSE_SHORT_FLAG | VERBOSE_FLAG => {
            verbosity = verbosity.saturating_add(1);
            saw_flag = true;
            false
        }
        TRACE_SHORT_FLAG => {
            verbosity = verbosity.saturating_add(VERBOSE_STEP);
            saw_flag = true;
            false
        }
        QUIET_SHORT_FLAG | QUIET_FLAG => {
            verbosity = verbosity.saturating_sub(1);
            saw_flag = true;
            false
        }
        ERROR_SHORT_FLAG => {
            verbosity = verbosity.saturating_sub(VERBOSE_STEP);
            saw_flag = true;
            false
        }
        _ => true,
    });
    // No flag means "defer to the configured level"; a flag maps to a level.
    if !saw_flag
    {
        return None;
    }
    return Some(match verbosity {
        i if i <= -VERBOSE_STEP => Level::Error,
        -1 => Level::Warn,
        0 => Level::Info,
        1 => Level::Debug,
        _ => Level::Trace,
    });
}

/// Remove a global `--<flag> <value>` option (usable anywhere on the line) and
/// return its value. A trailing flag with no following value is dropped and
/// ignored rather than swallowing the next flag.
pub(super) fn extract_flag_value_from_arguments(arguments: &mut Vec<String>, flag: &str) -> Option<String>
{
    let index = arguments.iter().position(|arg| arg == flag)?;
    arguments.remove(index);
    let value = arguments.get(index)?;
    if value.starts_with('-')
    {
        return None;
    }
    return Some(arguments.remove(index));
}

/// Ends the manager's options: every word after it (a game's launch
/// arguments) is passed on as it is.
pub(super) const END_OF_OPTIONS: &str = "--";

/// Remove and return the words from the first `--` on, `--` included, so no
/// option the manager reads anywhere on the line (`--game`, `--variant`,
/// `-v`) is taken from them.
pub(super) fn split_verbatim_from_arguments(arguments: &mut Vec<String>) -> Vec<String>
{
    let start = arguments
        .iter()
        .position(|argument| argument == END_OF_OPTIONS)
        .unwrap_or(arguments.len());
    return arguments.split_off(start);
}

/// Test index vocabulary.
#[cfg(test)]
pub(super) const SECOND_ARGUMENT_INDEX: usize = 2;

#[cfg(test)]
pub(super) const FOURTH_ARGUMENT_INDEX: usize = 4;
