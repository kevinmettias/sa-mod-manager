//! The shim's command line: the launch choice, the options before `--` and the Steam command after it.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice
{
    NoMods,
    /// The game as Steam installed it, with the manager's map open beside it.
    NoModsWithMap,
    /// The same, with the phone map alone on the PC and nothing of the manager on screen.
    NoModsWithPhone,
    Manager,
    LastProfile,
    /// The same, with the manager's map open beside the game.
    LastProfileWithMap,
    /// The same, with the phone map alone on the PC and nothing of the manager on screen.
    LastProfileWithPhone,
}

pub(super) struct Configuration
{
    pub(super) game_root: PathBuf,
    pub(super) manager: PathBuf,
    pub(super) display_name: String,
    pub(super) command: Vec<String>,
    pub(super) choice: Option<Choice>,
    pub(super) dry_run: bool,
}

pub(super) fn parse_configuration(arguments: Vec<String>) -> Result<Configuration, String>
{
    let mut game_root: Option<PathBuf> = None;
    let mut manager: Option<PathBuf> = None;
    let mut display_name: Option<String> = None;
    let mut choice: Option<Choice> = None;
    let mut dry_run = false;
    let mut command: Vec<String> = Vec::new();
    let mut remaining = arguments.into_iter();
    while let Some(argument) = remaining.next()
    {
        match argument.as_str()
        {
            "--" =>
            {
                command.extend(remaining.by_ref());
            }
            "--game" =>
            {
                game_root = Some(PathBuf::from(
                    remaining.next().ok_or("--game needs a path")?,
                ));
            }
            "--manager" =>
            {
                manager = Some(PathBuf::from(
                    remaining.next().ok_or("--manager needs a path")?,
                ));
            }
            "--name" =>
            {
                display_name = Some(remaining.next().ok_or("--name needs text")?);
            }
            "--choice" =>
            {
                choice = Some(parse_choice(
                    &remaining.next().ok_or("--choice needs a value")?,
                )?);
            }
            "--dry-run" =>
            {
                dry_run = true;
            }
            other =>
            {
                return Err(format!("unexpected shim argument `{other}`"));
            }
        }
    }
    let Some(first_word) = command.first() else {
        return Err("no game command was supplied after `--`".to_string());
    };
    let executable = PathBuf::from(first_word);
    let derived_root = executable
        .parent()
        .map(Path::to_path_buf)
        .ok_or("the game command has no parent folder")?;
    let game_root = game_root.unwrap_or(derived_root);
    let manager = match manager
    {
        Some(manager) => manager,
        None =>
        {
            let current = std::env::current_exe()
                .map_err(|error| format!("find the running shim: {error}"))?;
            current
                .parent()
                .map(|parent| parent.join("sa-mod-manager.exe"))
                .ok_or("the shim has no parent folder")?
        }
    };
    let display = display_name.unwrap_or_else(|| {
        game_root
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "game".to_string())
    });
    return Ok(Configuration {
        game_root,
        manager,
        display_name: display,
        command,
        choice,
        dry_run,
    });
}

pub(super) fn parse_choice(value: &str) -> Result<Choice, String>
{
    // dispatch-table: allow: fixed CLI choice parser for the platform shim binary
    return match value
    {
        "no-mods" | "vanilla" => Ok(Choice::NoMods),
        "no-mods-with-map" | "vanilla-with-map" => Ok(Choice::NoModsWithMap),
        "no-mods-with-phone" | "vanilla-with-phone" => Ok(Choice::NoModsWithPhone),
        "manager" => Ok(Choice::Manager),
        "last" | "last-profile" => Ok(Choice::LastProfile),
        "last-with-map" | "last-profile-with-map" => Ok(Choice::LastProfileWithMap),
        "last-with-phone" | "last-profile-with-phone" => Ok(Choice::LastProfileWithPhone),
        other => Err(format!("unknown shim choice `{other}`")),
    };
}
