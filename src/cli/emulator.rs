//! `emulator status|register|launch`: registered emulator state launchers, detected cores and launching a state.

use crate::prelude::{AppError, detect_emulators, DryRun, EmulatorProfile, launch_emulator_state, Path, PathBuf, read_emulator_profiles, register_emulator, state_directory};
use super::{usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, OutputMode, print_json_report};

pub(super) fn handle_emulator_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("emulator needs status, register or launch"))?;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut id: Option<String> = None;
    let mut core_id: Option<String> = None;
    let mut executable: Option<String> = None;
    let mut launch_arguments: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut profile: Option<String> = None;
    let mut dry_run = false;
    let mut state: Option<PathBuf> = None;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--id" =>
            {
                id = Some(iter.next().ok_or_else(|| usage_error("--id needs a value"))?);
            }
            "--core" =>
            {
                core_id = Some(iter.next().ok_or_else(|| usage_error("--core needs a value"))?);
            }
            "--executable" =>
            {
                executable =
                    Some(iter.next().ok_or_else(|| usage_error("--executable needs a path"))?);
            }
            "--arg" =>
            {
                launch_arguments
                    .push(iter.next().ok_or_else(|| usage_error("--arg needs a value"))?);
            }
            "--note" =>
            {
                notes.push(iter.next().ok_or_else(|| usage_error("--note needs text"))?);
            }
            "--profile" =>
            {
                profile =
                    Some(iter.next().ok_or_else(|| usage_error("--profile needs an id"))?);
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next().ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other =>
            {
                if state.is_some()
                {
                    return Err(usage_error("emulator takes one positional argument"));
                }
                state = Some(PathBuf::from(other));
            }
        }
    }
    // Only launch previews. `register` took the flag and ignored it,
    // replacing the profile registered under the same id.
    if dry_run && subcommand != "launch"
    {
        return Err(usage_error(&format!(
            "emulator {subcommand} has no --dry-run; only `emulator launch` previews"
        )));
    }
    return match subcommand.as_str()
    {
        "status" => print_emulator_status(&game_root, OutputMode::from_json(json)),

        "register" =>
        {
            let profile = register_emulator(
                &game_root,
                EmulatorProfile {
                    id: id.ok_or_else(|| usage_error("emulator register needs --id"))?,
                    core_id: core_id
                        .ok_or_else(|| usage_error("emulator register needs --core"))?,
                    executable: executable
                        .ok_or_else(|| usage_error("emulator register needs --executable"))?,
                    arguments: launch_arguments,
                    notes,
                },
            )?;
            if json
            {
                print_json_report(&profile)?;
            }
            else
            {
                println!(
                    "registered emulator profile {} (core {})",
                    profile.id, profile.core_id
                );
            }
            Ok(())
        }
        "launch" => launch_emulator_command(EmulatorLaunchOptions {
            game_root: &game_root,
            json,
            state,
            profile,
            dry_run,
        }),

        other =>
        {
            Err(usage_error(&format!(
                "unknown emulator subcommand `{other}`; expected status, register or launch"
            )))
        }
    };
}

/// Validate a state and launch its registered emulator.
pub(super) struct EmulatorLaunchOptions<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) json: bool,
    pub(super) state: Option<PathBuf>,
    pub(super) profile: Option<String>,
    pub(super) dry_run: bool,
}

/// Report emulator profiles and detected cores.
pub(super) fn print_emulator_status(game_root: &Path, json: OutputMode) -> Result<(), AppError>
{
    let profiles = read_emulator_profiles(&state_directory(game_root));
    let detected = detect_emulators();
    if json.is_json()
    {
        print_json_report(&serde_json::json!({
            "profiles": profiles,
            "detected": detected,
        }))?;
    }
    else
    {
        if profiles.is_empty()
        {
            println!("emulator profiles: none registered");
        }
        for profile in profiles
        {
            println!(
                "{}  core={} executable={}{}",
                profile.id,
                profile.core_id,
                profile.executable,
                if profile.is_passing_state() { " (passes {state})" } else { "" }
            );
        }
        if detected.is_empty()
        {
            println!("detected emulators: none in common paths");
        }
        for candidate in detected
        {
            println!(
                "detected: {} {} ({})",
                candidate.core_id, candidate.executable, candidate.source
            );
        }
    }
    return Ok(());

}

pub(super) fn launch_emulator_command(options: EmulatorLaunchOptions<'_>) -> Result<(), AppError>
{
    let game_root = options.game_root;
    let json = options.json;
    let state = options.state;
    let profile = options.profile;
    let dry_run = options.dry_run;
    let state =
        state.ok_or_else(|| usage_error("emulator launch needs a state path"))?;
    let report =
        launch_emulator_state(game_root, &state, profile.as_deref(), DryRun::from_dry_run(dry_run))?;
    if json
    {
        print_json_report(&report)?;
    }
    else
    {
        println!("emulator: {}", report.executable);
        println!("profile : {}", report.profile);
        println!("core    : {}", report.core_id);
        println!("state   : {}", report.state);
        println!("sha256  : {}", report.state_sha256);
        println!("state loaded: {}", report.state_loaded);
        if let Some(pid) = report.pid
        {
            println!("pid     : {pid}");
        }
        if let Some(session) = report.session.as_deref()
        {
            println!("session : {session}");
        }
        for note in report.notes
        {
            println!("note: {note}");
        }
    }
    return Ok(());

}
