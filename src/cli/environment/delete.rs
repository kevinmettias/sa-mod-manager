//! `environment delete`: move one environment to trash.

use super::{OutputMode, Confirmation, AppError, usage_error, delete_environment, print_json_report};

/// Move one environment to trash, reporting whether it existed.
pub(in crate::cli) fn delete_environment_command(
    game_root: &std::path::Path,
    profile: &str,
    json: OutputMode,
    confirmation: Confirmation,
) -> Result<(), AppError>
{
    if !confirmation.is_confirmed()
    {
        return Err(usage_error(
            "environment delete moves the environment to trash; re-run with --yes",
        ));
    }
    let removed = delete_environment(game_root, profile)?;
    if json.is_json()
    {
        let value = serde_json::json!({
            "profile": profile,
            "removed": removed,
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!(
        "environment {}: {}",
        if removed { "moved to trash" } else { "not built" },
        profile
    );
    return Ok(());
}
