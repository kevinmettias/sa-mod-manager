//! `launch.toml`: how the game is started.

use super::{
    KnownFields, optional_string_list, parse_extensible_strategy, parse_known_fields, required_text,
    validate_discovery_name,
};
use crate::prelude::*;

/// A store launcher program a launch hands off to, identified by its program
/// name and a folder fragment that tells it apart from any other program of
/// the same name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PlatformLauncherSpec
{
    pub(crate) program: String,
    pub(crate) folder: String,
}

/// Launch behavior a package declares: game programs that play the game
/// themselves, game programs that hand off to a store launcher, and the store
/// launcher programs themselves.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct LaunchSpec
{
    /// Launch strategy this policy executes (declared in `launch.toml`);
    /// reporting and launch resolution read this same field.
    // strategy-selection: strategy
    pub(crate) strategy: Option<crate::game::LaunchStrategy>,
    pub(crate) direct_programs: Vec<String>,
    pub(crate) platform_launcher_games: Vec<String>,
    pub(crate) platform_launchers: Vec<PlatformLauncherSpec>,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["launch"]),
    ("launch", &["strategy", "direct_programs", "platform_launcher_games", "platform_launcher"]),
    ("launch.platform_launcher", &["program", "folder"]),
];

pub(super) fn parse_launch_spec(path: &Path) -> Result<LaunchSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("launch").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [launch] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            table,
            "launch",
            &crate::game::LaunchStrategy::ALL,
            crate::game::LaunchStrategy::id,
            crate::game::LaunchStrategy::Custom,
        )?
        .unwrap_or(crate::game::LaunchStrategy::Exe),
    );
    let direct_programs = optional_string_list(table, "direct_programs")?;
    let mut direct_seen = BTreeSet::new();
    for program in &direct_programs
    {
        validate_discovery_name("direct program", program)?;
        if !direct_seen.insert(program.to_ascii_lowercase())
        {
            return Err(format!(
                "{} direct program `{program}` is declared more than once",
                path.display()
            ));
        }
    }
    let platform_launcher_games = optional_string_list(table, "platform_launcher_games")?;
    let mut launcher_game_seen = BTreeSet::new();
    for program in &platform_launcher_games
    {
        validate_discovery_name("platform launcher game", program)?;
        if !launcher_game_seen.insert(program.to_ascii_lowercase())
        {
            return Err(format!(
                "{} platform launcher game `{program}` is declared more than once",
                path.display()
            ));
        }
    }
    let mut platform_launchers = Vec::new();
    let mut launcher_programs = BTreeSet::new();
    if let Some(entries) = table.get("platform_launcher")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `launch.platform_launcher` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("launch.platform_launcher entries must be tables".to_string());
            };
            let program = required_text(entry, "program")?.to_string();
            validate_discovery_name("platform launcher program", &program)?;
            if !launcher_programs.insert(program.to_ascii_lowercase())
            {
                return Err(format!(
                    "{} platform launcher program `{program}` is declared more than once",
                    path.display()
                ));
            }
            let folder = required_text(entry, "folder")?.to_string();
            if folder.trim().is_empty() || folder.contains('/')
            {
                return Err(format!(
                    "platform launcher folder `{folder}` must be a non-empty Windows path fragment"
                ));
            }
            platform_launchers.push(PlatformLauncherSpec { program, folder });
        }
    }
    if direct_programs.is_empty()
        && platform_launcher_games.is_empty()
        && platform_launchers.is_empty()
    {
        return Err(
            "launch capability must declare direct programs, platform launcher games or platform launchers"
                .to_string(),
        );
    }
    return Ok(LaunchSpec {
        strategy,
        direct_programs,
        platform_launcher_games,
        platform_launchers,
    });
}
