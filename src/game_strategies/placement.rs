//! Placement strategy helpers: package-declared destination maps for target kinds and overlay trees.

use crate::prelude::{AppError, TargetKind};
use std::path::{Path, PathBuf};

#[cfg(feature = "game-strategies")]
pub(crate) use sa_mod_manager_game_strategies::PlacementStrategy;

#[cfg(not(feature = "game-strategies"))]
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: PlacementStrategy
pub(crate) enum PlacementStrategy
{
    DestinationMap,
    Custom(String),
}

#[cfg(not(feature = "game-strategies"))]
impl PlacementStrategy
{
    pub(crate) const ALL: [PlacementStrategy; 1] = [PlacementStrategy::DestinationMap];

    pub(crate) fn id(&self) -> &str
    {
        return match self
        {
            PlacementStrategy::DestinationMap => "destination-map",
            PlacementStrategy::Custom(id) => id.as_str(),
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}

/// Execute a resolved placement strategy against the package policy it names.
/// A custom strategy is resolved through its plugin by the game context before
/// reaching this built-in dispatch.
pub(crate) fn resolve_placement(
    strategy: PlacementStrategy,
    spec: &crate::capabilities::package_store::PlacementSpec,
) -> DestinationMap
{
    return match strategy
    {
        PlacementStrategy::DestinationMap | PlacementStrategy::Custom(_) =>
        {
            DestinationMap::from_spec(spec)
        }
    };
}

/// Resolve a package-contributed placement strategy by invoking its plugin
/// with the package policy as the base. The response may override any policy
/// field; the host validates every field before execution uses the map.
pub(crate) fn resolve_custom_placement_with_plugin(
    plugin: &crate::capabilities::package_store::ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &crate::model::StrategyId,
    base: &crate::capabilities::package_store::PlacementSpec,
) -> Result<crate::capabilities::package_store::PlacementSpec, AppError>
{
    if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolvePlacement)
    {
        return Err(AppError::Usage(format!(
            "placement strategy `{strategy_id}` plugin `{}` does not declare `resolve_placement`",
            plugin.id
        )));
    }
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        game_root,
        crate::capabilities::PluginOperation::ResolvePlacement.id(),
        &serde_json::json!({
            "strategy": strategy_id.as_str(),
            "placement": placement_policy_json(base),
        }),
    )?;
    return apply_placement_response(plugin.id.as_str(), strategy_id, base, &response);
}

fn placement_policy_json(
    spec: &crate::capabilities::package_store::PlacementSpec,
) -> serde_json::Value
{
    let destinations: serde_json::Map<String, serde_json::Value> = spec
        .destinations
        .iter()
        .map(|(key, value)| {
            return (
                key.as_str().to_string(),
                serde_json::Value::String(value.clone()),
            );
        })
        .collect();
    let readme_targets: serde_json::Map<String, serde_json::Value> = spec
        .readme_targets
        .iter()
        .map(|(key, value)| {
            return (
                key.as_str().to_string(),
                serde_json::Value::String(value.clone()),
            );
        })
        .collect();
    let runtime_requirements: serde_json::Map<String, serde_json::Value> = spec
        .runtime_requirements
        .iter()
        .map(|(key, value)| {
            return (
                key.as_str().to_string(),
                serde_json::Value::String(value.clone()),
            );
        })
        .collect();
    let destination_aliases: serde_json::Map<String, serde_json::Value> = spec
        .destination_aliases
        .iter()
        .map(|(key, value)| {
            return (
                key.clone(),
                serde_json::Value::String(value.as_str().to_string()),
            );
        })
        .collect();
    let readme_target_roles: serde_json::Map<String, serde_json::Value> = spec
        .readme_target_roles
        .iter()
        .map(|(key, value)| {
            return (
                key.clone(),
                serde_json::Value::String(value.as_str().to_string()),
            );
        })
        .collect();
    return serde_json::json!({
        "destinations": destinations,
        "overlay_folders": spec.overlay_folders,
        "root_aliases": spec.root_aliases,
        "root_phrases": spec.root_phrases,
        "game_directories": spec.game_directories,
        "readme_asset_folders": spec.readme_asset_folders,
        "readme_targets": readme_targets,
        "readme_archive_targets": spec.readme_archive_targets,
        "keep_unknown_folders": spec.keep_unknown_folders,
        "preserve_source_trees": spec.preserve_source_trees,
        "runtime_providers": spec.runtime_providers,
        "runtime_requirements": runtime_requirements,
        "loader_destination": spec.loader_destination.as_ref().map(|id| return id.as_str()),
        "apply_order": spec.apply_order.iter().map(|id| return id.as_str()).collect::<Vec<_>>(),
        "destination_aliases": destination_aliases,
        "readme_target_roles": readme_target_roles,
    });
}

fn apply_placement_response(
    plugin_id: &str,
    strategy_id: &crate::model::StrategyId,
    base: &crate::capabilities::package_store::PlacementSpec,
    response: &serde_json::Value,
) -> Result<crate::capabilities::package_store::PlacementSpec, AppError>
{
    let Some(object) = response.as_object() else
    {
        return Err(AppError::Usage(format!(
            "plugin `{plugin_id}` placement strategy `{strategy_id}` must return a JSON object"
        )));
    };
    let invalid = |reason: String| {
        return AppError::Usage(format!(
            "plugin `{plugin_id}` placement strategy `{strategy_id}`: {reason}"
        ));
    };
    let mut resolved = base.clone();
    if let Some(value) = object.get("destinations")
    {
        let Some(table) = value.as_object() else
        {
            return Err(invalid("field `destinations` must be an object".to_string()));
        };
        let mut destinations = std::collections::BTreeMap::new();
        for (key, value) in table
        {
            let Some(destination) = value.as_str() else
            {
                return Err(invalid(format!("destination `{key}` must be a string")));
            };
            let id = crate::prelude::DestinationId::parse(key)
                .map_err(|reason| return invalid(format!("destination key: {reason}")))?;
            crate::capabilities::package_store::validate_relative_destination(
                key,
                destination,
            )
            .map_err(|reason| return invalid(reason))?;
            destinations.insert(id, destination.replace('\\', "/"));
        }
        resolved.destinations = destinations;
    }
    if let Some(value) = object.get("overlay_folders")
    {
        resolved.overlay_folders = placement_folder_list(value, "overlay_folders", &invalid)?;
    }
    if let Some(value) = object.get("root_aliases")
    {
        resolved.root_aliases = placement_folder_list(value, "root_aliases", &invalid)?;
    }
    if let Some(value) = object.get("root_phrases")
    {
        let phrases = placement_string_list(value, "root_phrases", &invalid)?;
        let mut normalized = Vec::with_capacity(phrases.len());
        for phrase in phrases
        {
            let trimmed = phrase.trim().to_ascii_lowercase();
            if trimmed.is_empty()
            {
                return Err(invalid("root phrase must not be empty".to_string()));
            }
            normalized.push(trimmed);
        }
        resolved.root_phrases = normalized;
    }
    if let Some(value) = object.get("game_directories")
    {
        resolved.game_directories =
            placement_folder_list(value, "game_directories", &invalid)?;
    }
    if let Some(value) = object.get("readme_asset_folders")
    {
        resolved.readme_asset_folders =
            placement_folder_list(value, "readme_asset_folders", &invalid)?;
    }
    if let Some(value) = object.get("readme_targets")
    {
        resolved.readme_targets = placement_destination_value_map(value, "readme_targets", &invalid)?;
    }
    if let Some(value) = object.get("readme_archive_targets")
    {
        let targets = placement_string_list(value, "readme_archive_targets", &invalid)?;
        let mut normalized = Vec::with_capacity(targets.len());
        for target in targets
        {
            let id = crate::prelude::DestinationId::parse(&target.to_ascii_lowercase())
                .map_err(|reason| return invalid(format!("readme archive target `{target}`: {reason}")))?;
            if !resolved.readme_targets.contains_key(&id)
            {
                return Err(invalid(format!(
                    "readme archive target `{target}` must name a declared readme target"
                )));
            }
            normalized.push(id.as_str().to_string());
        }
        resolved.readme_archive_targets = normalized;
    }
    if let Some(value) = object.get("keep_unknown_folders")
    {
        let Some(enabled) = value.as_bool() else
        {
            return Err(invalid("field `keep_unknown_folders` must be a boolean".to_string()));
        };
        resolved.keep_unknown_folders = enabled;
    }
    if let Some(value) = object.get("preserve_source_trees")
    {
        let Some(enabled) = value.as_bool() else
        {
            return Err(invalid("field `preserve_source_trees` must be a boolean".to_string()));
        };
        resolved.preserve_source_trees = enabled;
    }
    if let Some(value) = object.get("runtime_providers")
    {
        let providers = placement_string_list(value, "runtime_providers", &invalid)?;
        for provider in &providers
        {
            if provider.is_empty()
                || provider.len() > 64
                || !provider.chars().all(|character| {
                    return character.is_ascii_lowercase()
                        || character.is_ascii_digit()
                        || character == '-';
                })
            {
                return Err(invalid(format!(
                    "runtime provider `{provider}` must be a lowercase identifier"
                )));
            }
        }
        resolved.runtime_providers = providers;
    }
    if let Some(value) = object.get("runtime_requirements")
    {
        resolved.runtime_requirements =
            placement_destination_value_map(value, "runtime_requirements", &invalid)?;
    }
    if let Some(value) = object.get("loader_destination")
    {
        resolved.loader_destination = match value
        {
            serde_json::Value::Null => None,
            serde_json::Value::String(text) =>
            {
                Some(crate::prelude::DestinationId::parse(text.trim()).map_err(|reason| {
                    return invalid(format!("loader_destination: {reason}"));
                })?)
            }
            _ => return Err(invalid("field `loader_destination` must be a string or null".to_string())),
        };
    }
    if let Some(value) = object.get("apply_order")
    {
        let entries = placement_string_list(value, "apply_order", &invalid)?;
        let mut order = Vec::with_capacity(entries.len());
        for entry in entries
        {
            let id = crate::prelude::DestinationId::parse(entry.trim())
                .map_err(|reason| return invalid(format!("apply_order: {reason}")))?;
            if order.contains(&id)
            {
                return Err(invalid(format!("apply_order repeats destination `{id}`")));
            }
            order.push(id);
        }
        resolved.apply_order = order;
    }
    if let Some(value) = object.get("destination_aliases")
    {
        let Some(table) = value.as_object() else
        {
            return Err(invalid("field `destination_aliases` must be an object".to_string()));
        };
        let mut aliases = std::collections::BTreeMap::new();
        for (alias, target) in table
        {
            let normalized = alias.trim().to_ascii_lowercase().replace('\\', "/");
            if normalized.is_empty()
            {
                return Err(invalid("destination alias must not be empty".to_string()));
            }
            let Some(target) = target.as_str() else
            {
                return Err(invalid(format!(
                    "destination alias `{alias}` must name a destination string"
                )));
            };
            let target = crate::prelude::DestinationId::parse(target.trim())
                .map_err(|reason| return invalid(format!("destination alias `{alias}`: {reason}")))?;
            aliases.insert(normalized, target);
        }
        resolved.destination_aliases = aliases;
    }
    if let Some(value) = object.get("readme_target_roles")
    {
        let Some(table) = value.as_object() else
        {
            return Err(invalid("field `readme_target_roles` must be an object".to_string()));
        };
        let mut roles = std::collections::BTreeMap::new();
        for (role, key) in table
        {
            let role = role.trim().to_ascii_lowercase();
            if role.is_empty()
            {
                return Err(invalid("readme role must not be empty".to_string()));
            }
            let Some(key) = key.as_str() else
            {
                return Err(invalid(format!("readme role `{role}` must name a readme target key")));
            };
            let key = crate::prelude::DestinationId::parse(key.trim())
                .map_err(|reason| return invalid(format!("readme role `{role}`: {reason}")))?;
            if !resolved.readme_targets.contains_key(&key)
            {
                return Err(invalid(format!(
                    "readme role `{role}` target `{key}` must name a declared readme target"
                )));
            }
            roles.insert(role, key);
        }
        resolved.readme_target_roles = roles;
    }
    return Ok(resolved);
}

fn placement_string_list(
    value: &serde_json::Value,
    field: &str,
    invalid: &impl Fn(String) -> AppError,
) -> Result<Vec<String>, AppError>
{
    let Some(items) = value.as_array() else
    {
        return Err(invalid(format!("field `{field}` must be an array of strings")));
    };
    let mut strings = Vec::with_capacity(items.len());
    for item in items
    {
        let Some(text) = item.as_str() else
        {
            return Err(invalid(format!("field `{field}` must be an array of strings")));
        };
        strings.push(text.to_string());
    }
    return Ok(strings);
}

fn placement_folder_list(
    value: &serde_json::Value,
    field: &str,
    invalid: &impl Fn(String) -> AppError,
) -> Result<Vec<String>, AppError>
{
    let strings = placement_string_list(value, field, invalid)?;
    for folder in &strings
    {
        crate::capabilities::package_store::validate_folder_name(field, folder)
            .map_err(|reason| return invalid(reason))?;
    }
    return Ok(strings);
}

fn placement_destination_value_map(
    value: &serde_json::Value,
    field: &str,
    invalid: &impl Fn(String) -> AppError,
) -> Result<std::collections::BTreeMap<crate::prelude::DestinationId, String>, AppError>
{
    let Some(table) = value.as_object() else
    {
        return Err(invalid(format!("field `{field}` must be an object")));
    };
    let mut map = std::collections::BTreeMap::new();
    for (key, value) in table
    {
        let Some(text) = value.as_str() else
        {
            return Err(invalid(format!("`{field}` entry `{key}` must be a string")));
        };
        let id = crate::prelude::DestinationId::parse(key)
            .map_err(|reason| return invalid(format!("`{field}` key: {reason}")))?;
        crate::capabilities::package_store::validate_relative_destination(field, text)
            .map_err(|reason| return invalid(reason))?;
        map.insert(id, text.replace('\\', "/"));
    }
    return Ok(map);
}

/// Package-defined placement for a game with no compiled adapter: a
/// destination map from target kind key to a folder relative to the game
/// root. A kind the package does not map installs at the game root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DestinationMap
{
    destinations: std::collections::BTreeMap<crate::prelude::DestinationId, String>,
    overlay_folders: Vec<String>,
    root_aliases: Vec<String>,
    root_phrases: Vec<String>,
    game_directories: Vec<String>,
    readme_asset_folders: Vec<String>,
    readme_targets: std::collections::BTreeMap<crate::prelude::DestinationId, String>,
    readme_archive_targets: Vec<String>,
    destination_aliases: std::collections::BTreeMap<String, crate::prelude::DestinationId>,
    readme_target_roles: std::collections::BTreeMap<String, crate::prelude::DestinationId>,
    keep_unknown_folders: bool,
    preserve_source_trees: bool,
    runtime_providers: Vec<String>,
    runtime_requirements: std::collections::BTreeMap<crate::prelude::DestinationId, String>,
    loader_destination: Option<crate::prelude::DestinationId>,
    apply_order: Vec<crate::prelude::DestinationId>,
}

impl DestinationMap
{
    pub(crate) fn from_spec(spec: &crate::capabilities::package_store::PlacementSpec) -> Self
    {
        return Self {
            destinations: spec.destinations.clone(),
            overlay_folders: spec.overlay_folders.clone(),
            root_aliases: spec.root_aliases.clone(),
            root_phrases: spec.root_phrases.clone(),
            game_directories: spec.game_directories.clone(),
            readme_asset_folders: spec.readme_asset_folders.clone(),
            readme_targets: spec.readme_targets.clone(),
            readme_archive_targets: spec.readme_archive_targets.clone(),
            destination_aliases: spec.destination_aliases.clone(),
            readme_target_roles: spec.readme_target_roles.clone(),
            keep_unknown_folders: spec.keep_unknown_folders,
            preserve_source_trees: spec.preserve_source_trees,
            runtime_providers: spec.runtime_providers.clone(),
            runtime_requirements: spec.runtime_requirements.clone(),
            loader_destination: spec.loader_destination.clone(),
            apply_order: spec.apply_order.clone(),
        };
    }

    pub(crate) fn game_directories(&self) -> &[String]
    {
        return &self.game_directories;
    }

    pub(crate) fn root_aliases(&self) -> &[String]
    {
        return &self.root_aliases;
    }

    pub(crate) fn root_phrases(&self) -> &[String]
    {
        return &self.root_phrases;
    }

    pub(crate) fn runtime_providers(&self) -> &[String]
    {
        return &self.runtime_providers;
    }

    pub(crate) fn runtime_requirements(
        &self,
    ) -> &std::collections::BTreeMap<crate::prelude::DestinationId, String>
    {
        return &self.runtime_requirements;
    }

    pub(crate) fn loader_destination(&self) -> Option<&crate::prelude::DestinationId>
    {
        return self.loader_destination.as_ref();
    }

    pub(crate) fn apply_order(&self) -> &[crate::prelude::DestinationId]
    {
        return &self.apply_order;
    }

    pub(crate) fn loader_destination_folder(&self) -> Option<String>
    {
        let key = self.loader_destination.as_ref()?;
        let template = self.destinations.get(key)?;
        return first_destination_folder(template);
    }

    pub(crate) fn destination_kind_for_folder(&self, folder: &str) -> Option<String>
    {
        let wanted = folder.trim_matches('/').to_ascii_lowercase();
        if wanted.is_empty()
        {
            return None;
        }
        for (key, template) in &self.destinations
        {
            if first_destination_folder(template).is_some_and(|name| return name == wanted)
            {
                return Some(key.as_str().to_string());
            }
        }
        for (key, target) in &self.readme_targets
        {
            let lower = crate::reporting::normalize_path(target)
                .trim_matches('/')
                .to_ascii_lowercase();
            if lower == wanted || lower.starts_with(&format!("{wanted}/"))
            {
                return Some(key.as_str().to_string());
            }
        }
        return None;
    }

    pub(crate) fn readme_asset_folders(&self) -> &[String]
    {
        return &self.readme_asset_folders;
    }

    pub(crate) fn readme_target(&self, key: &str) -> Option<&str>
    {
        let key = crate::prelude::DestinationId::parse(key).ok()?;
        return self.readme_targets.get(&key).map(String::as_str);
    }

    pub(crate) fn readme_target_for_role(&self, role: &str) -> Option<&str>
    {
        let key = self.readme_target_roles.get(role)?;
        return self.readme_targets.get(key).map(String::as_str);
    }

    pub(crate) fn aliases(&self) -> &std::collections::BTreeMap<String, crate::prelude::DestinationId>
    {
        return &self.destination_aliases;
    }

    pub(crate) fn canonical_destination_key(&self, key: &str) -> String
    {
        let normalized = key.trim().to_ascii_lowercase().replace('\\', "/");
        return self
            .destination_aliases
            .get(&normalized)
            .map(|destination| return destination.as_str().to_string())
            .unwrap_or(normalized);
    }

    /// Package-declared readme target keys that name image/archive folders.
    pub(crate) fn readme_archive_targets(&self) -> &[String]
    {
        return &self.readme_archive_targets;
    }

    /// Whether a package source already carries a game-tree prefix this
    /// placement declares (`update/...`, `Mods/...`) and where it lands.
    pub(crate) fn overlay_target(&self, game_root: &Path, source: &str) -> Option<PathBuf>
    {
        if !self.preserve_source_trees
        {
            return None;
        }
        if self.overlay_folders.is_empty() && self.root_aliases.is_empty()
        {
            return None;
        }
        let folders: Vec<&str> = self.overlay_folders.iter().map(String::as_str).collect();
        let aliases: Vec<&str> = self.root_aliases.iter().map(String::as_str).collect();
        return super::overlay::nested_overlay_target(game_root, source, &aliases, &folders);
    }

    pub(crate) fn keeps_unknown_folders(&self) -> bool
    {
        return self.keep_unknown_folders;
    }

    /// The game-relative destination a readme line spells out as a path, using
    /// this package's overlay folders and root aliases as its vocabulary.
    pub(crate) fn readme_path_target(&self, game_root: &Path, line: &str) -> Option<PathBuf>
    {
        let aliases: Vec<&str> = self.root_aliases.iter().map(String::as_str).collect();
        let folders: Vec<&str> = self.overlay_folders.iter().map(String::as_str).collect();
        return super::readme_path::absolute_path_target(game_root, line, &aliases, &folders);
    }

    /// Whether the package placement map declares this destination key.
    pub(crate) fn has_destination(&self, key: &str) -> bool
    {
        let Ok(id) = crate::prelude::DestinationId::parse(key) else
        {
            return false;
        };
        return self.destinations.contains_key(&id);
    }

    pub(crate) fn target_root(&self, kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
    {
        let key = kind.to_string();
        return self
            .destination_target_root(&key, game_root, package_id)
            .unwrap_or_else(|| game_root.to_path_buf());
    }

    /// The package-relative destination template for a target kind, with
    /// `{package}` and `{loader_package}` resolved for `package_id`.
    pub(crate) fn destination_template(&self, kind: &TargetKind, package_id: &str) -> Option<String>
    {
        let destination = self
            .destinations
            .get(&crate::prelude::DestinationId::parse(kind.key()).ok()?)?;
        let resolved = if destination.contains("{loader_package}")
        {
            destination
                .replace("{package}", package_id)
                .replace(
                    "{loader_package}",
                    &crate::settings::modloader_folder_name(package_id),
                )
        }
        else
        {
            destination.replace("{package}", package_id)
        };
        let trimmed = resolved.trim_matches('/');
        return Some(if trimmed.is_empty() || trimmed == "." {
            ".".to_string()
        } else {
            trimmed.to_string()
        });
    }

    /// The destination for one placement key (a target kind name or a package
    /// component id), when the map declares it. `None` lets the caller fall
    /// back to the general target kind.
    pub(crate) fn destination_target_root(
        &self,
        key: &str,
        game_root: &Path,
        package_id: &str,
    ) -> Option<PathBuf>
    {
        let destination = self
            .destinations
            .get(&crate::prelude::DestinationId::parse(key).ok()?)?;
        let resolved = if destination.contains("{loader_package}")
        {
            destination
                .replace("{package}", package_id)
                .replace(
                    "{loader_package}",
                    &crate::settings::modloader_folder_name(package_id),
                )
        }
        else
        {
            destination.replace("{package}", package_id)
        };
        let trimmed = resolved.trim_matches('/');
        if trimmed.is_empty() || trimmed == "."
        {
            return Some(game_root.to_path_buf());
        }
        return Some(game_root.join(trimmed));
    }
}

fn first_destination_folder(template: &str) -> Option<String>
{
    let normalized = template.replace('\\', "/");
    let first = normalized
        .trim_matches('/')
        .split('/')
        .next()?
        .split('{')
        .next()?
        .trim()
        .to_ascii_lowercase();
    if first.is_empty() || first == "."
    {
        return None;
    }
    return Some(first);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::package_store::PlacementSpec;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};
    use std::collections::BTreeMap;

    fn base_spec() -> PlacementSpec
    {
        return PlacementSpec {
            strategy: Some(PlacementStrategy::Custom("seventh-placement".to_string())),
            destinations: BTreeMap::new(),
            overlay_folders: Vec::new(),
            root_aliases: Vec::new(),
            root_phrases: Vec::new(),
            game_directories: Vec::new(),
            readme_asset_folders: Vec::new(),
            readme_targets: BTreeMap::new(),
            readme_archive_targets: Vec::new(),
            keep_unknown_folders: false,
            preserve_source_trees: true,
            runtime_providers: Vec::new(),
            runtime_requirements: BTreeMap::new(),
            loader_destination: None,
            apply_order: Vec::new(),
            destination_aliases: BTreeMap::new(),
            readme_target_roles: BTreeMap::new(),
        };
    }

    #[test]
    fn a_placement_strategy_plugin_resolves_the_destination_map()
    {
        let root = test_fixture_root("placement-plugin");
        let plugin = stub_plugin(
            &root.join("plugin"),
            "seventh.placement",
            &["resolve_placement"],
            r#"{"destinations":{"asi":"custom/plugins"},"apply_order":["asi"],"loader_destination":"asi"}"#,
        );
        let strategy_id = crate::model::StrategyId::parse("seventh-placement").expect("valid strategy id");
        let resolved = resolve_custom_placement_with_plugin(&plugin, &root, &strategy_id, &base_spec())
            .expect("placement plugin resolves");
        let map = DestinationMap::from_spec(&resolved);
        let kind = TargetKind::custom(crate::prelude::DestinationId::parse("asi").expect("destination id"));
        assert_eq!(map.target_root(&kind, &root, "pkg"), root.join("custom").join("plugins"));
        assert_eq!(map.loader_destination_folder().as_deref(), Some("custom"));
        assert_eq!(resolved.apply_order.len(), 1);

        let bad = stub_plugin(
            &root.join("bad-plugin"),
            "seventh.bad-placement",
            &["resolve_placement"],
            r#"{"destinations":{"asi":"../escape"}}"#,
        );
        let error = resolve_custom_placement_with_plugin(&bad, &root, &strategy_id, &base_spec())
            .expect_err("escaping placement destination is refused");
        assert!(error.to_string().contains("stay inside the game root"), "{error}");
        remove_fixture_tree(&root);
    }
}
