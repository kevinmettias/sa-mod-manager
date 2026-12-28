//! `game.toml`: the game's name, ids and words.

use super::{KnownFields, LoadedPackage, optional_string_list, parse_known_fields};
use crate::prelude::*;

/// Game metadata and external integration identifiers a package declares in
/// `game.toml`: a display name, a Nexus game domain and a Vortex game bucket.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct GameMetadataSpec
{
    pub name: Option<String>,
    pub nexus: Option<String>,
    pub vortex: Option<String>,
    pub(crate) vortex_aliases: Vec<String>,
    /// Acronyms in mod and profile names, as a reader expects them written
    /// (`XyZ` rather than `Xyz`). An entry of more than one word also says how
    /// the same words run together are written: `ABC II` for `abcii`.
    pub acronyms: Vec<String>,
    pub online_services: Option<bool>,
    pub offline_launch_args: Vec<String>,
    pub placement_rules: Vec<String>,
    /// How the player lets this game run in a window without a border, so that it stays on
    /// the screen while another window is in front.
    pub run_in_window: Option<String>,
    pub tool_package_export: Option<bool>,
    /// What the packages of the game's modding tool call this game (`ui.tool_package_target`).
    pub tool_package_target: Option<String>,
    /// The game's name in the notes of such a package (`ui.tool_package_game_name`).
    pub tool_package_game_name: Option<String>,
    /// Content extensions an export of such a package takes by default.
    pub tool_package_extensions: Vec<String>,
    /// The game-relative archive an export suggests as its target.
    pub tool_package_archive: Option<String>,
    /// Extensions of the archives an export may target.
    pub tool_package_archive_extensions: Vec<String>,
}

pub(super) fn merge_metadata_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.metadata.is_some();
    for dependency in dependencies
    {
        let Some(metadata) = &dependency.metadata else
        {
            continue;
        };
        let target = resolved.metadata.get_or_insert_with(GameMetadataSpec::default);
        if target.name.is_none()
        {
            target.name = metadata.name.clone();
        }
        if target.nexus.is_none()
        {
            target.nexus = metadata.nexus.clone();
        }
        if target.vortex.is_none()
        {
            target.vortex = metadata.vortex.clone();
        }
        for alias in &metadata.vortex_aliases
        {
            if !target.vortex_aliases.contains(alias)
            {
                target.vortex_aliases.push(alias.clone());
            }
        }
        if target.run_in_window.is_none()
        {
            target.run_in_window = metadata.run_in_window.clone();
        }
        if target.online_services.is_none()
        {
            target.online_services = metadata.online_services;
        }
        if target.tool_package_export.is_none()
        {
            target.tool_package_export = metadata.tool_package_export;
        }
        if target.tool_package_target.is_none()
        {
            target.tool_package_target = metadata.tool_package_target.clone();
        }
        if target.tool_package_game_name.is_none()
        {
            target.tool_package_game_name = metadata.tool_package_game_name.clone();
        }
        for extension in &metadata.tool_package_extensions
        {
            if !target.tool_package_extensions.contains(extension)
            {
                target.tool_package_extensions.push(extension.clone());
            }
        }
        if target.tool_package_archive.is_none()
        {
            target.tool_package_archive = metadata.tool_package_archive.clone();
        }
        for extension in &metadata.tool_package_archive_extensions
        {
            if !target.tool_package_archive_extensions.contains(extension)
            {
                target.tool_package_archive_extensions.push(extension.clone());
            }
        }
        for acronym in &metadata.acronyms
        {
            if !target.acronyms.contains(acronym)
            {
                target.acronyms.push(acronym.clone());
            }
        }
        for argument in &metadata.offline_launch_args
        {
            if !target.offline_launch_args.contains(argument)
            {
                target.offline_launch_args.push(argument.clone());
            }
        }
        for rule in &metadata.placement_rules
        {
            if !target.placement_rules.contains(rule)
            {
                target.placement_rules.push(rule.clone());
            }
        }
    }
    if !declared
        && resolved.metadata.as_ref().is_some_and(|metadata| {
            metadata.name.is_none()
                && metadata.nexus.is_none()
                && metadata.vortex.is_none()
                && metadata.vortex_aliases.is_empty()
                && metadata.run_in_window.is_none()
                && metadata.online_services.is_none()
                && metadata.offline_launch_args.is_empty()
                && metadata.placement_rules.is_empty()
                && metadata.tool_package_export.is_none()
                && metadata.tool_package_target.is_none()
                && metadata.tool_package_game_name.is_none()
                && metadata.tool_package_extensions.is_empty()
                && metadata.tool_package_archive.is_none()
                && metadata.tool_package_archive_extensions.is_empty()
                && metadata.acronyms.is_empty()
        })
    {
        resolved.metadata = None;
    }
}

/// The file extensions one `[ui]` list names: lowercased, without their dot.
fn extension_list(table: &toml::Table, path: &Path, key: &str) -> Result<Vec<String>, String>
{
    let mut extensions = Vec::new();
    for extension in optional_string_list(table, key)?
    {
        let lower = extension.trim().trim_start_matches('.').to_ascii_lowercase();
        if lower.is_empty()
            || !lower
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!(
                "{} field `ui.{key}` entry `{extension}` is not a file extension",
                path.display()
            ));
        }
        if !extensions.contains(&lower)
        {
            extensions.push(lower);
        }
    }
    return Ok(extensions);
}

/// The acronyms of `[game]`, each written once.
fn parse_acronyms(table: &toml::Table, path: &Path) -> Result<Vec<String>, String>
{
    let mut acronyms = Vec::new();
    for acronym in optional_string_list(table, "acronyms")?
    {
        let spelling = acronym.split_whitespace().collect::<Vec<_>>().join(" ");
        let is_plain = spelling
            .chars()
            .all(|character| return character.is_alphanumeric() || character == ' ');
        if spelling.is_empty() || !is_plain
        {
            return Err(format!(
                "{} field `game.acronyms` entry `{acronym}` must be letters and digits, written as a reader expects them",
                path.display()
            ));
        }
        if !acronyms.contains(&spelling)
        {
            acronyms.push(spelling);
        }
    }
    return Ok(acronyms);
}

/// The archive an export for the game's modding tool suggests, as a path inside the game folder.
fn parse_tool_package_archive(table: &toml::Table, path: &Path) -> Result<Option<String>, String>
{
    let Some(value) = table.get("tool_package_archive") else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("{} field `ui.tool_package_archive` must be a string", path.display()));
    };
    let archive = text.trim().replace('\\', "/");
    let is_inside_game = !archive.contains(':')
        && archive
            .split('/')
            .all(|part| return !part.is_empty() && part != "." && part != "..");
    if !is_inside_game
    {
        return Err(format!(
            "{} field `ui.tool_package_archive` must be a file path relative to the game folder",
            path.display()
        ));
    }
    return Ok(Some(archive));
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["game", "integrations", "online", "ui", "strategies"]),
    ("game", &["name", "acronyms", "run_in_window"]),
    ("integrations", &["nexus", "vortex", "vortex_aliases"]),
    ("online", &["services", "offline_launch_args"]),
    (
        "ui",
        &[
            "tool_package_export", "tool_package_target", "tool_package_game_name", "tool_package_archive",
            "tool_package_extensions", "tool_package_archive_extensions", "placement_rules",
        ],
    ),
];

pub(super) fn parse_game_metadata_spec(path: &Path) -> Result<GameMetadataSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let mut spec = GameMetadataSpec::default();
    if let Some(game) = root.get("game")
    {
        let Some(table) = game.as_table() else
        {
            return Err(format!("{} field `game` must be a table", path.display()));
        };
        if let Some(name) = table.get("name")
        {
            let Some(text) = name.as_str() else
            {
                return Err(format!("{} field `game.name` must be a string", path.display()));
            };
            let trimmed = text.trim();
            if trimmed.is_empty()
            {
                return Err(format!("{} field `game.name` must not be empty", path.display()));
            }
            spec.name = Some(trimmed.to_string());
        }
        spec.acronyms = parse_acronyms(table, path)?;
        if let Some(advice) = table.get("run_in_window")
        {
            let text = advice.as_str().map(str::trim).filter(|text| return !text.is_empty());
            let text = text.ok_or_else(|| return format!("{} field `game.run_in_window` must be a text that is not empty", path.display()))?;
            spec.run_in_window = Some(text.to_string());
        }
    }
    if let Some(integrations) = root.get("integrations")
    {
        let Some(table) = integrations.as_table() else
        {
            return Err(format!("{} field `integrations` must be a table", path.display()));
        };
        for (key, field) in [("nexus", &mut spec.nexus), ("vortex", &mut spec.vortex)]
        {
            let Some(value) = table.get(key) else
            {
                continue;
            };
            let Some(text) = value.as_str() else
            {
                return Err(format!("{} field `integrations.{key}` must be a string", path.display()));
            };
            let trimmed = text.trim();
            if trimmed.is_empty()
                || trimmed.len() > 64
                || !trimmed
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!(
                    "{} integration `{key}` value `{text}` must be a short identifier",
                    path.display()
                ));
            }
            *field = Some(trimmed.to_string());
        }
        for alias in optional_string_list(table, "vortex_aliases")?
        {
            let trimmed = alias.trim();
            if trimmed.is_empty()
                || trimmed.len() > 64
                || !trimmed
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
            {
                return Err(format!(
                    "{} integration `vortex_aliases` entry `{alias}` must be a short identifier",
                    path.display()
                ));
            }
            if !spec.vortex_aliases.iter().any(|known| return known.eq_ignore_ascii_case(trimmed))
            {
                spec.vortex_aliases.push(trimmed.to_string());
            }
        }
    }
    if let Some(online) = root.get("online")
    {
        let Some(table) = online.as_table() else
        {
            return Err(format!("{} field `online` must be a table", path.display()));
        };
        if let Some(services) = table.get("services")
        {
            let Some(value) = services.as_bool() else
            {
                return Err(format!(
                    "{} field `online.services` must be a boolean",
                    path.display()
                ));
            };
            spec.online_services = Some(value);
        }
        for argument in optional_string_list(table, "offline_launch_args")?
        {
            let trimmed = argument.trim();
            if trimmed.is_empty()
            {
                return Err(format!(
                    "{} field `online.offline_launch_args` has an empty argument",
                    path.display()
                ));
            }
            spec.offline_launch_args.push(trimmed.to_string());
        }
    }
    if let Some(ui) = root.get("ui")
    {
        let Some(table) = ui.as_table() else
        {
            return Err(format!("{} field `ui` must be a table", path.display()));
        };
        if let Some(scaffold) = table.get("tool_package_export")
        {
            let Some(value) = scaffold.as_bool() else
            {
                return Err(format!(
                    "{} field `ui.tool_package_export` must be a boolean",
                    path.display()
                ));
            };
            spec.tool_package_export = Some(value);
        }
        if let Some(target) = table.get("tool_package_target")
        {
            let Some(text) = target.as_str() else
            {
                return Err(format!(
                    "{} field `ui.tool_package_target` must be a string",
                    path.display()
                ));
            };
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_control)
            {
                return Err(format!(
                    "{} field `ui.tool_package_target` must be a non-empty single line",
                    path.display()
                ));
            }
            spec.tool_package_target = Some(trimmed.to_string());
        }
        if let Some(game_name) = table.get("tool_package_game_name")
        {
            let Some(text) = game_name.as_str() else
            {
                return Err(format!(
                    "{} field `ui.tool_package_game_name` must be a string",
                    path.display()
                ));
            };
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.chars().any(char::is_control)
            {
                return Err(format!(
                    "{} field `ui.tool_package_game_name` must be a non-empty single line",
                    path.display()
                ));
            }
            spec.tool_package_game_name = Some(trimmed.to_string());
        }
        spec.tool_package_extensions = extension_list(table, path, "tool_package_extensions")?;
        spec.tool_package_archive_extensions =
            extension_list(table, path, "tool_package_archive_extensions")?;
        spec.tool_package_archive = parse_tool_package_archive(table, path)?;
        for rule in optional_string_list(table, "placement_rules")?
        {
            let trimmed = rule.trim();
            if trimmed.is_empty()
            {
                return Err(format!(
                    "{} field `ui.placement_rules` has an empty rule",
                    path.display()
                ));
            }
            spec.placement_rules.push(trimmed.to_string());
        }
    }
    if root.contains_key("strategies")
    {
        return Err(format!(
            "{} field `strategies` is not supported: declare each strategy id in the policy file that executes it (placement.toml, deployment.toml, load-order.toml, conflicts.toml, launch.toml, saves.toml, bootstrap.toml)",
            path.display()
        ));
    }
    if spec.name.is_none()
        && spec.nexus.is_none()
        && spec.vortex.is_none()
        && spec.online_services.is_none()
        && spec.offline_launch_args.is_empty()
        && spec.placement_rules.is_empty()
        && spec.tool_package_export.is_none()
        && spec.tool_package_target.is_none()
        && spec.tool_package_game_name.is_none()
        && spec.tool_package_extensions.is_empty()
        && spec.tool_package_archive.is_none()
        && spec.tool_package_archive_extensions.is_empty()
        && spec.acronyms.is_empty()
    {
        return Err(format!(
            "{} declares no game metadata, integrations or online policy",
            path.display()
        ));
    }
    return Ok(spec);
}
