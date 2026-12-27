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
pub struct PlatformLauncherSpec
{
    pub program: String,
    pub folder: String,
}

/// Launch behavior a package declares: game programs that play the game
/// themselves, game programs that hand off to a store launcher, and the store
/// launcher programs themselves.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LaunchSpec
{
    /// Launch strategy this policy executes (declared in `launch.toml`);
    /// reporting and launch resolution read this same field.
    // strategy-selection: strategy
    pub strategy: Option<crate::strategies::LaunchStrategy>,
    pub direct_programs: Vec<String>,
    /// The programs a launch starts, most preferred first, when the install
    /// has one of them: a choice of which of the game's own executables to
    /// run. It changes nothing else: discovery, variants and the game-version
    /// fingerprint keep reading the variant's executables in their order.
    /// A game uses it when Windows' compatibility database matches one name of
    /// its program and loads fixes into it that break the game, while the same
    /// file under another name gets none.
    pub preferred_programs: Vec<String>,
    pub platform_launcher_games: Vec<String>,
    pub platform_launchers: Vec<PlatformLauncherSpec>,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["launch"]),
    ("launch", &["strategy", "direct_programs", "preferred_programs", "platform_launcher_games", "platform_launcher"]),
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
            &crate::strategies::LaunchStrategy::ALL,
            crate::strategies::LaunchStrategy::id,
            crate::strategies::LaunchStrategy::Custom,
        )?
        .unwrap_or(crate::strategies::LaunchStrategy::Exe),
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
    let preferred_programs = optional_string_list(table, "preferred_programs")?;
    let mut preferred_seen = BTreeSet::new();
    for program in &preferred_programs
    {
        validate_discovery_name("preferred program", program)?;
        if !preferred_seen.insert(program.to_ascii_lowercase())
        {
            return Err(format!(
                "{} preferred program `{program}` is declared more than once",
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
    for program in &preferred_programs
    {
        let declared = direct_programs
            .iter()
            .chain(platform_launcher_games.iter())
            .any(|known| known.eq_ignore_ascii_case(program));
        if !declared
        {
            return Err(format!(
                "{} preferred program `{program}` is not one of the direct programs or platform launcher games",
                path.display()
            ));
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
        preferred_programs,
        platform_launcher_games,
        platform_launchers,
    });
}
