//! The positional argument `environment` and `environment mode` accept, and the state it updates.

use super::{AppError, usage_error};

/// The parsed state an environment command's positional argument updates.
pub(in crate::cli) struct EnvironmentPositional<'a>
{
    pub(in crate::cli) subcommand: &'a str,
    pub(in crate::cli) profile: &'a mut Option<String>,
    pub(in crate::cli) mode: &'a mut Option<String>,
}

/// Accept a positional argument for `environment`/`environment mode`.
pub(in crate::cli) fn accept_environment_positional(
    value: &str,
    state: EnvironmentPositional<'_>,
) -> Result<(), AppError>
{
    let EnvironmentPositional {
        subcommand,
        profile,
        mode,
    } = state;
    if subcommand == "mode" && profile.is_some()
    {
        if mode.is_some()
        {
            return Err(usage_error(
                "environment mode takes native, environment or vfs",
            ));
        }
        *mode = Some(value.to_string());
        return Ok(());
    }
    if profile.is_some()
    {
        return Err(usage_error("environment takes exactly one profile"));
    }
    *profile = Some(value.to_string());
    return Ok(());
}
