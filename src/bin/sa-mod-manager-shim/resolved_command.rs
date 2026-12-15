//! Finding the game executable inside the Steam command, refusing one outside the game root.

use std::path::PathBuf;
use super::Configuration;

pub(super) struct ResolvedCommand
{
    pub(super) executable: PathBuf,
    pub(super) arguments: Vec<String>,
}

pub(super) fn resolve_command(configuration: &Configuration) -> Result<ResolvedCommand, String>
{
    let root = configuration
        .game_root
        .canonicalize()
        .map_err(|error| {
            format!(
                "resolve game root {}: {error}",
                configuration.game_root.display()
            )
        })?;
    let mut resolved: Option<(PathBuf, &[String])> = None;
    for end in 1..=configuration.command.len()
    {
        let Some((words, rest)) = configuration.command.split_at_checked(end) else {
            break;
        };
        let candidate = words.join(" ");
        let mut path = PathBuf::from(&candidate);
        if !path.is_file()
        {
            // Steam may pass a path relative to the game folder even when
            // the shim inherited a different working directory.
            let rooted = configuration.game_root.join(&candidate);
            if rooted.is_file()
            {
                path = rooted;
            }
        }
        if path.is_file()
        {
            resolved = Some((path, rest));
            break;
        }
    }
    let Some((executable, arguments)) = resolved else {
        return Err(format!(
            "the Steam command executable was not found: {}",
            configuration.command.first().map_or("", String::as_str)
        ));
    };
    let canonical = executable.canonicalize().map_err(|error| {
        format!("resolve game executable {}: {error}", executable.display())
    })?;
    if !canonical.starts_with(&root)
    {
        return Err(format!(
            "refusing to launch {} outside the game root {}",
            canonical.display(),
            root.display()
        ));
    }
    if !configuration.manager.is_file()
    {
        return Err(format!(
            "mod manager not found: {}",
            configuration.manager.display()
        ));
    }
    return Ok(ResolvedCommand {
        executable: canonical,
        arguments: arguments.to_vec(),
    });
}
