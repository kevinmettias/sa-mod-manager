//! The shim's command line: the launch choice, the options before `--` and the Steam command after it.

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice
{
    NoMods,
    Manager,
    LastProfile,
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
    let mut after_separator = false;
    let mut index = 0;
    while index < arguments.len()
    {
        let argument = &arguments[index];
        if after_separator
        {
            command.push(argument.clone());
            index += 1;
            continue;
        }
        match argument.as_str()
        {
            "--" =>
            {
                after_separator = true;
                index += 1;
            }
            "--game" =>
            {
                index += 1;
                game_root = Some(PathBuf::from(
                    arguments.get(index).ok_or("--game needs a path")?,
                ));
                index += 1;
            }
            "--manager" =>
            {
                index += 1;
                manager = Some(PathBuf::from(
                    arguments.get(index).ok_or("--manager needs a path")?,
                ));
                index += 1;
            }
            "--name" =>
            {
                index += 1;
                display_name =
                    Some(arguments.get(index).ok_or("--name needs text")?.clone());
                index += 1;
            }
            "--choice" =>
            {
                index += 1;
                choice = Some(parse_choice(
                    arguments.get(index).ok_or("--choice needs a value")?,
                )?);
                index += 1;
            }
            "--dry-run" =>
            {
                dry_run = true;
                index += 1;
            }
            other =>
            {
                return Err(format!("unexpected shim argument `{other}`"));
            }
        }
    }
    if command.is_empty()
    {
        return Err("no game command was supplied after `--`".to_string());
    }
    let executable = PathBuf::from(&command[0]);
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
    return match value
    {
        "no-mods" | "vanilla" => Ok(Choice::NoMods),
        "manager" => Ok(Choice::Manager),
        "last" | "last-profile" => Ok(Choice::LastProfile),
        other => Err(format!("unknown shim choice `{other}`")),
    };
}
