//! `launch-active`: launch the active profile through its deployment mode.

use crate::prelude::{AppError, Command, DeploymentMode, ErrorContext, effective_deployment_mode, ensure_supported_install, prepare_environment_for_launch, read_active_profile, read_profile_json, safe_name, state_directory};
use super::{parse_game_root_from_arguments, default_game_root_path, usage_error, print_json_report};
use crate::ui::{BuildProgressRequest, run_with_build_progress};
use crate::workspace::{CowBuildReport, is_environment_build_due, prepare_environment_for_launch_with_progress};
use crate::workspace::steam_play::{PlaySession, note_play};
use std::path::Path;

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
    // A launch's diagnostics go to the game's own log. It was opened only as
    // a side effect of taking the run lock, so a launch of a current
    // environment, and the game session it ran, logged nothing at all.
    crate::logging::open_for_game_root(&game_root);
    ensure_supported_install(&game_root)?;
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
    let mode = effective_deployment_mode(&game_root, &profile_json);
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
    // Steam's Stop ends the shim that started this; the game then ends too,
    // and the child below, seeing it close, cleans up as after any session.
    crate::game_launch::end_game_when_launcher_exits(&game_root);
    // A game that freezes is dumped while it is stuck, so the freeze can be
    // diagnosed: otherwise it leaves no record at all.
    crate::game_launch::capture_hung_game(&game_root);
    // Who has the screen while the game runs, for the report of a crash: a
    // game in exclusive fullscreen that loses the screen can break mid-scene.
    crate::game_launch::watch_game_focus(&game_root);
    let started_unix = crate::prelude::unix_now();
    // As the UI's Play does: an environment never built is built, and one the
    // profile or the game changed since is rebuilt, before it launches.
    if matches!(mode, DeploymentMode::Environment)
        && let Some(report) = prepare_environment_with_window(&game_root, &profile)?
    {
        println!(
            "built environment: {} ({} overlay files)",
            report.environment_root, report.stats.overlay_files
        );
        // Stopped from Steam while it built: the environment is kept for the
        // next launch, and no game starts after the player asked to stop.
        if crate::game_launch::has_launcher_exited()
        {
            println!("the Steam launch ended while the environment was built; it is ready for the next launch");
            return Ok(());
        }
    }
    command
        .args(&child_arguments)
        .env_remove(crate::game_launch::STOP_WITH_PID_VARIABLE);
    let mods = profile_json.mods.iter().filter(|entry| return entry.enabled).map(|entry| return entry.id.clone()).collect();
    let play_started_unix = crate::prelude::unix_now();
    let status = command
        .status()
        .with_context(|| format!("launch active profile `{profile}`"))?;
    // Steam says how long a game was played in all, and never with what.
    note_play(
        &game_root,
        PlaySession {
            started_unix: play_started_unix,
            ended_unix: crate::prelude::unix_now(),
            profile: Some(profile.clone()),
            mods: Some(mods),
            failed: Some(!status.success()),
            through_manager: Some(true),
            ..PlaySession::default()
        },
    );
    if !status.success()
    {
        // The child said the game failed; say where it crashed and where the
        // evidence is, below its error, where the Steam launch shows it.
        let runtime_root = match mode
        {
            DeploymentMode::Environment => crate::workspace::active_environment_root(&game_root),
            DeploymentMode::Native | DeploymentMode::Vfs => game_root.clone(),
        };
        if let Some(summary) = crate::game_launch::report_crash_since(&game_root, &runtime_root, &profile, started_unix)
        {
            eprintln!("{}", summary.message());
        }
    }
    std::process::exit(status.code().unwrap_or(1));
}

/// Prepare the environment, in a window that shows the build's progress when
/// one is due. A launch from Steam has no window of its own, and a build can
/// copy the whole game: minutes in which the launch looked dead, so it was
/// stopped part way.
fn prepare_environment_with_window(game_root: &Path, profile: &str) -> Result<Option<CowBuildReport>, AppError>
{
    if !is_environment_build_due(game_root, profile)
    {
        return prepare_environment_for_launch(game_root, profile);
    }
    let request = BuildProgressRequest {
        game_name: crate::game::discover_install_at(game_root)
            .map_or_else(|| game_root.display().to_string(), |install| install.display_name),
        game_root: game_root.to_path_buf(),
        profile: profile.to_string(),
    };
    let owned_root = game_root.to_path_buf();
    let owned_profile = profile.to_string();
    return run_with_build_progress(request, move |progress| {
        return prepare_environment_for_launch_with_progress(&owned_root, &owned_profile, Some(progress));
    })?;
}
