//! `placement.toml`: where a mod's content goes in the game folder.

use super::{
    KnownFields, optional_string_list, parse_extensible_strategy, parse_known_fields,
    validate_folder_name, validate_relative_destination,
};
use crate::prelude::*;

/// Where a package's game puts each kind of content, declared by the
/// `placement` capability as a destination map: target kind key -> relative
/// folder under the game root. `{package}` in a destination is replaced by the
/// installing package id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementSpec
{
    /// Placement strategy this policy executes (declared in
    /// `placement.toml`); execution dispatches on it and reporting reads it.
    // strategy-selection: strategy
    pub strategy: Option<crate::strategies::PlacementStrategy>,
    pub destinations: std::collections::BTreeMap<DestinationId, String>,
    /// Folder prefixes a package source may already carry as a game-tree path
    /// (`update/`, `common/`, ...); the tree is kept from that segment onward.
    pub overlay_folders: Vec<String>,
    /// Wrapper folder names that name the game itself and are stripped.
    pub root_aliases: Vec<String>,
    /// Readme phrases that name the install folder for this package.
    pub root_phrases: Vec<String>,
    /// Game-folder names readme placement treats as game directories beside
    /// the readme's named folders.
    pub game_directories: Vec<String>,
    /// Game asset folders a readme line may name as copy destinations or
    /// sources ("data", "models", ...).
    pub readme_asset_folders: Vec<String>,
    /// Readme target destinations by canonical word (`cleo`, `modloader`,
    /// `scripts`, `plugins`, `gta3_img`).
    pub readme_targets: std::collections::BTreeMap<DestinationId, String>,
    /// Readme target keys naming archive-folders whose contents install inside
    /// a package loader tree (`gta3_img` in the bundled package data).
    pub readme_archive_targets: Vec<String>,
    /// Whether an unrecognized top-level payload folder keeps its own name
    /// under the game root instead of flattening into it.
    pub keep_unknown_folders: bool,
    /// Whether a package source carrying a declared game-tree prefix
    /// (`update/...`, `Mods/...`) keeps that tree. False for a ModLoader game
    /// whose game-tree names are readme vocabulary rather than overlay roots.
    pub preserve_source_trees: bool,
    /// Runtime capabilities this package provides (for example a mod loader);
    /// destinations may require one through `runtime_requirements`.
    pub runtime_providers: Vec<String>,
    /// Destination key -> runtime capability it requires. A destination whose
    /// required runtime this package does not provide falls back to the
    /// package's direct-managed destination instead of claiming a runtime the
    /// game does not have.
    pub runtime_requirements: BTreeMap<DestinationId, String>,
    /// Destination key of the package's loader tree (for readme overlay
    /// placement), when the package declares one.
    pub loader_destination: Option<DestinationId>,
    /// Order in which destination kinds apply, lowest first.
    pub apply_order: Vec<DestinationId>,
    /// Where content of each kind goes: the route a shared component rule names, to one of this
    /// package's own destinations. What a file is says the rule; where it belongs says the game.
    pub routes: BTreeMap<DestinationId, DestinationId>,
    /// Other spellings of a destination, and ids that older records of this game hold.
    pub destination_aliases: BTreeMap<String, DestinationId>,
    /// Semantic role (`loader`, `script`, `scripts`, `plugins`) -> readme target key.
    pub readme_target_roles: BTreeMap<String, DestinationId>,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    (
        "",
        &[
            "strategy", "destinations", "runtime_providers", "loader_destination", "apply_order",
            "runtime_requirements", "overlay", "root_phrases", "readme_archive_targets",
            "keep_unknown_folders", "game_directories", "readme_asset_folders", "readme_targets",
            "aliases", "readme_roles", "routes",
        ],
    ),
    ("overlay", &["folders", "root_aliases", "preserve_source_trees"]),
];

pub(super) fn parse_placement_spec(path: &Path) -> Result<PlacementSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(destinations) = root.get("destinations").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have a [destinations] table", path.display()));
    };
    let strategy = Some(
        parse_extensible_strategy(
            &root,
            "placement",
            &crate::strategies::PlacementStrategy::ALL,
            crate::strategies::PlacementStrategy::id,
            crate::strategies::PlacementStrategy::Custom,
        )?
        .unwrap_or(crate::strategies::PlacementStrategy::DestinationMap),
    );
    let runtime_providers = optional_string_list(&root, "runtime_providers")?;
    for provider in &runtime_providers
    {
        if provider.is_empty()
            || provider.len() > 64
            || !provider
                .chars()
                .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
        {
            return Err(format!(
                "runtime provider `{provider}` must be a lowercase identifier"
            ));
        }
    }
    let loader_destination = match root.get("loader_destination")
    {
        None => None,
        Some(value) =>
        {
            let Some(text) = value.as_str() else
            {
                return Err(format!(
                    "{} field `loader_destination` must be a string",
                    path.display()
                ));
            };
            Some(
                DestinationId::parse(text)
                    .map_err(|reason| format!("loader destination: {reason}"))?,
            )
        }
    };
    let mut apply_order = Vec::new();
    for entry in optional_string_list(&root, "apply_order")?
    {
        let id = DestinationId::parse(&entry)
            .map_err(|reason| format!("apply order destination: {reason}"))?;
        if apply_order.contains(&id)
        {
            return Err(format!("apply order lists `{entry}` twice"));
        }
        apply_order.push(id);
    }
    let mut runtime_requirements = BTreeMap::new();
    if let Some(value) = root.get("runtime_requirements")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!(
                "{} field `runtime_requirements` must be a table",
                path.display()
            ));
        };
        for (destination, requirement) in table
        {
            let destination_id = DestinationId::parse(destination)
                .map_err(|reason| format!("runtime requirement destination: {reason}"))?;
            let Some(requirement) = requirement.as_str() else
            {
                return Err(format!(
                    "runtime requirement for `{destination}` must be a string"
                ));
            };
            if requirement.is_empty()
                || requirement.len() > 64
                || !requirement
                    .chars()
                    .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
            {
                return Err(format!(
                    "runtime requirement `{requirement}` for `{destination}` must be a lowercase identifier"
                ));
            }
            runtime_requirements.insert(destination_id, requirement.to_string());
        }
    }
    let mut map = std::collections::BTreeMap::new();
    for (kind, value) in destinations
    {
        let Some(destination) = value.as_str() else
        {
            return Err(format!("destination for `{kind}` must be a string"));
        };
        let destination_id = DestinationId::parse(kind)
            .map_err(|reason| format!("destination key: {reason}"))?;
        validate_relative_destination(kind, destination)?;
        map.insert(destination_id, destination.replace('\\', "/"));
    }
    let mut preserve_source_trees = true;
    let (overlay_folders, root_aliases) = match root.get("overlay").and_then(toml::Value::as_table)
    {
        Some(overlay) =>
        {
            let folders = optional_string_list(overlay, "folders")?;
            for folder in &folders
            {
                validate_folder_name("overlay folder", folder)?;
            }
            let aliases = optional_string_list(overlay, "root_aliases")?;
            for alias in &aliases
            {
                validate_folder_name("root alias", alias)?;
            }
            if let Some(value) = overlay.get("preserve_source_trees")
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err("field `overlay.preserve_source_trees` must be a boolean".to_string());
                };
                preserve_source_trees = enabled;
            }
            (folders, aliases)
        }
        None => (Vec::new(), Vec::new()),
    };
    let mut root_phrases = optional_string_list(&root, "root_phrases")?;
    for phrase in &mut root_phrases
    {
        let trimmed = phrase.trim().to_ascii_lowercase();
        if trimmed.is_empty()
        {
            return Err("root phrase must not be empty".to_string());
        }
        *phrase = trimmed;
    }
    let mut readme_archive_targets = optional_string_list(&root, "readme_archive_targets")?;
    let keep_unknown_folders = match root.get("keep_unknown_folders")
    {
        None => false,
        Some(value) => value
            .as_bool()
            .ok_or_else(|| "field `keep_unknown_folders` must be a boolean".to_string())?,
    };
    let game_directories = optional_string_list(&root, "game_directories")?;
    for folder in &game_directories
    {
        validate_folder_name("game directory", folder)?;
    }
    let readme_asset_folders = optional_string_list(&root, "readme_asset_folders")?;
    for folder in &readme_asset_folders
    {
        validate_folder_name("readme asset folder", folder)?;
    }
    let mut readme_targets = std::collections::BTreeMap::new();
    if let Some(value) = root.get("readme_targets")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `readme_targets` must be a table", path.display()));
        };
        for (key, value) in table
        {
            let Some(target) = value.as_str() else
            {
                return Err(format!("readme target `{key}` must be a string"));
            };
            let key = DestinationId::parse(key)
                .map_err(|reason| format!("readme target key: {reason}"))?;
            validate_relative_destination("readme target", target)?;
            readme_targets.insert(key, target.replace('\\', "/"));
        }
    }
    for key in &mut readme_archive_targets
    {
        let normalized = key.to_ascii_lowercase();
        let Ok(id) = DestinationId::parse(&normalized) else
        {
            return Err(format!("readme archive target `{key}` is not a valid target key"));
        };
        if !readme_targets.contains_key(&id)
        {
            return Err(format!(
                "readme archive target `{key}` must name a declared readme target"
            ));
        }
        *key = normalized;
    }
    let mut destination_aliases = BTreeMap::new();
    if let Some(value) = root.get("aliases")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!("{} field `aliases` must be a table", path.display()));
        };
        for (alias, target) in table
        {
            let normalized = alias.trim().to_ascii_lowercase().replace('\\', "/");
            if normalized.is_empty()
            {
                return Err(format!("{} destination alias must not be empty", path.display()));
            }
            let Some(target) = target.as_str() else
            {
                return Err(format!(
                    "destination alias `{alias}` must name a destination string"
                ));
            };
            let target = DestinationId::parse(target.trim())
                .map_err(|reason| format!("destination alias `{alias}`: {reason}"))?;
            if destination_aliases.contains_key(&normalized)
            {
                return Err(format!(
                    "{} destination alias `{normalized}` is declared more than once",
                    path.display()
                ));
            }
            destination_aliases.insert(normalized, target);
        }
    }
    let routes = parse_routes(&root, path)?;
    let mut readme_target_roles = BTreeMap::new();
    if let Some(value) = root.get("readme_roles")
    {
        let Some(table) = value.as_table() else
        {
            return Err(format!(
                "{} field `readme_roles` must be a table",
                path.display()
            ));
        };
        for (role, key) in table
        {
            let role = role.trim().to_ascii_lowercase();
            if role.is_empty()
            {
                return Err(format!("{} readme role must not be empty", path.display()));
            }
            let Some(key) = key.as_str() else
            {
                return Err(format!(
                    "readme role `{role}` must name a readme target key"
                ));
            };
            let key = DestinationId::parse(key.trim()).map_err(|reason| {
                return format!("readme role `{role}`: {reason}");
            })?;
            if !readme_targets.contains_key(&key)
            {
                return Err(format!(
                    "readme role `{role}` target `{key}` must name a declared readme target"
                ));
            }
            if readme_target_roles.contains_key(&role)
            {
                return Err(format!(
                    "{} readme role `{role}` is declared more than once",
                    path.display()
                ));
            }
            readme_target_roles.insert(role, key);
        }
    }
    return Ok(PlacementSpec {
        strategy,
        destinations: map,
        overlay_folders,
        root_aliases,
        root_phrases,
        game_directories,
        readme_asset_folders,
        readme_targets,
        readme_archive_targets,
        keep_unknown_folders,
        preserve_source_trees,
        runtime_providers,
        runtime_requirements,
        loader_destination,
        apply_order,
        routes,
        destination_aliases,
        readme_target_roles,
    });
}

fn parse_routes(root: &toml::Table, path: &Path) -> Result<BTreeMap<DestinationId, DestinationId>, String>
{
    let Some(value) = root.get("routes") else
    {
        return Ok(BTreeMap::new());
    };
    let Some(table) = value.as_table() else
    {
        return Err(format!("{} field `routes` must be a table", path.display()));
    };
    let mut routes = BTreeMap::new();
    for (route, destination) in table
    {
        let Some(destination) = destination.as_str() else
        {
            return Err(format!("route `{route}` must name a destination"));
        };
        let route_id = DestinationId::parse(route.trim()).map_err(|reason| return format!("route `{route}`: {reason}"))?;
        let destination =
            DestinationId::parse(destination.trim()).map_err(|reason| return format!("route `{route}`: {reason}"))?;
        routes.insert(route_id, destination);
    }
    return Ok(routes);
}

impl PlacementSpec
{
    /// The destination of this game that takes content of the kind `route` names. `None` when the
    /// game says nothing about it: such content goes to the game folder.
    ///
    /// A package that has no route for it but a destination of that name means that one, and one
    /// from before there were routes names the destination as the rules did then.
    pub fn destination_of_route(&self, route: &DestinationId) -> Option<DestinationId>
    {
        if let Some(destination) = self.routes.get(route)
        {
            return Some(destination.clone());
        }
        if self.destinations.contains_key(route)
        {
            return Some(route.clone());
        }
        return crate::published_names::first_destination_of_route(route.as_str())
            .and_then(|name| return DestinationId::parse(name).ok())
            .filter(|destination| return self.destinations.contains_key(destination));
    }
}
