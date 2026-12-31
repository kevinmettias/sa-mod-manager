//! Printing what would be launched, for `--dry-run`, instead of launching it.

use super::{Configuration, ResolvedCommand, Choice};

pub(super) fn print_plan(
    configuration: &Configuration,
    resolved: &ResolvedCommand,
    profile: Option<&str>,
)
{
    let choice = match configuration.choice
    {
        Some(Choice::NoMods) => "no-mods",
        Some(Choice::NoModsWithMap) => "no-mods-with-map",
        Some(Choice::NoModsWithPhone) => "no-mods-with-phone",
        Some(Choice::Manager) => "manager",
        Some(Choice::LastProfile) => "last",
        Some(Choice::LastProfileWithMap) => "last-with-map",
        Some(Choice::LastProfileWithPhone) => "last-with-phone",
        None => "prompt",
    };
    println!("choice: {choice}");
    println!("game-root: {}", configuration.game_root.display());
    println!("executable: {}", resolved.executable.display());
    println!("arguments: {}", resolved.arguments.join(" "));
    println!("manager: {}", configuration.manager.display());
    println!("profile: {}", profile.unwrap_or(""));
}
