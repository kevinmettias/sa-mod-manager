//! `environment mode`: show or set how a profile launches.

use super::{EnvironmentCommandContext, AppError, state_directory, read_profile_json, profile_deployment, DeploymentMode, usage_error, set_profile_deployment, print_json_report};

pub(in crate::cli) fn environment_mode_command(
    context: EnvironmentCommandContext<'_>,
    mode_value: Option<String>,
) -> Result<(), AppError>
{
    let path = state_directory(context.game_root)
        .join("profiles")
        .join(format!("{}.json", context.profile));
    let profile_json = read_profile_json(&path)?;
    let mut mode = profile_deployment(&profile_json);
    if let Some(requested) = mode_value
    {
        mode = DeploymentMode::from_key(&requested)
            .ok_or_else(|| usage_error("environment mode must be native, environment or vfs"))?;
        set_profile_deployment(context.game_root, context.profile, mode)?;
    }
    if context.json
    {
        let value = serde_json::json!({
            "profile": context.profile,
            "deployment": mode.as_key(),
        });
        print_json_report(&value)?;
        return Ok(());
    }
    println!("{}: deployment mode {}", context.profile, mode.as_key());
    return Ok(());
}
