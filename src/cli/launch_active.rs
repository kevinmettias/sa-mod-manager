//! `launch-active`: launch the active profile through its deployment mode.

use crate::prelude::{AppError, Command, DeploymentMode, ErrorContext, prepare_environment_for_launch, profile_deployment, read_active_profile, read_profile_json, safe_name, state_directory};
use super::{parse_game_root_from_arguments, default_game_root_path, usage_error, print_json_report};

/// Launch the active profile through the deployment mode it declares. The
/// Steam shim calls this with `--game`; a native profile materializes and rolls
/// back, an environment uses the managed save session, and a VFS profile uses
/// the provider. The child is a fresh manager process so locking, outcomes and
/// exit codes remain identical to a direct CLI launch.
pub(super) fn handle_launch_active_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut dry_run = false;
    let mut json = false;
    let mut rest = Vec::new();
    for argument in arguments
    {
        match argument.as_str()
        {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            _ => rest.push(argument),
        }
    }
    let game_root = parse_game_root_from_arguments(rest, default_game_root_path())?;
    let profile = read_active_profile(&game_root);
    let profile_path = state_directory(&game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&profile)));
    if !profile_path.is_file()
    {
        return Err(usage_error(&format!(
            "active profile `{profile}` has no profile JSON; open the manager and select a profile"
        )));
    }
    let profile_json = read_profile_json(&profile_path)?;
    let mode = profile_deployment(&profile_json);
    let executable = std::env::current_exe()?;
    let mut command = Command::new(&executable);
    let mut child_arguments: Vec<String> = Vec::new();
    match mode
    {
        DeploymentMode::Environment =>
        {
            child_arguments.push("environment".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
        DeploymentMode::Native =>
        {
            child_arguments.push("prepare-run".to_string());
            child_arguments.push(profile.clone());
            child_arguments.push("--launch".to_string());
        }
        DeploymentMode::Vfs =>
        {
            child_arguments.push("vfs".to_string());
            child_arguments.push("launch".to_string());
            child_arguments.push(profile.clone());
        }
    }
    if matches!(mode, DeploymentMode::Environment | DeploymentMode::Vfs)
        && crate::settings::is_cloud_saves_allowed()
    {
        child_arguments.push("--allow-cloud".to_string());
    }
    child_arguments.push("--game".to_string());
    child_arguments.push(game_root.display().to_string());
    if dry_run
    {
        if json
        {
            let value = serde_json::json!({
                "profile": profile,
                "mode": mode.as_key(),
                "executable": executable.display().to_string(),
                "arguments": child_arguments,
            });
            print_json_report(&value)?;
        }
        else
        {
            println!("profile: {profile}");
            println!("mode: {}", mode.as_key());
            println!(
                "command: {} {}",
                executable.display(),
                child_arguments.join(" ")
            );
        }
        return Ok(());
    }
    // As the UI's Play does: an environment never built is built, and one the
    // profile or the game changed since is rebuilt, before it launches.
    if matches!(mode, DeploymentMode::Environment)
        && let Some(report) = prepare_environment_for_launch(&game_root, &profile)?
    {
        println!(
            "built environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        );
    }
    // Steam's Stop ends the shim that started this; the game then ends too,
    // and the child below, seeing it close, cleans up as after any session.
    crate::game_launch::end_game_when_launcher_exits(&game_root);
    command
        .args(&child_arguments)
        .env_remove(crate::game_launch::STOP_WITH_PID_VARIABLE);
    let status = command
        .status()
        .with_context(|| format!("launch active profile `{profile}`"))?;
    std::process::exit(status.code().unwrap_or(1));
}
