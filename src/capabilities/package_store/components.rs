//! `components.toml`: which files belong to which loader or component.

use super::plugin_scope::belongs_to_a_game;
use super::{KnownFields, LoadedPackage, optional_string_list, parse_known_fields, required_text};
use crate::prelude::*;

/// One package-defined content component: a recognition rule for a game's own
/// mod file kinds. Matching files become direct-managed content the package's
/// placement destination map routes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PackageComponentRule
{
    pub(crate) id: ComponentId,
    pub(crate) contains: Vec<String>,
    pub(crate) prefixes: Vec<String>,
    pub(crate) suffixes: Vec<String>,
    /// Package-selected placement route for this component (open id + report
    /// label); `None` means the rule only classifies content.
    #[serde(skip_serializing)]
    pub(crate) strategy: Option<TargetStrategy>,
    /// Whether the generic route detector creates a candidate for this rule.
    pub(crate) route: bool,
    /// Whether the candidate's source root is the top-level folder.
    pub(crate) top_root: bool,
    /// Whether route detection only accepts `contains` matches in the first
    /// path segment (a root folder), while classification may still match
    /// anywhere.
    pub(crate) root_only: bool,
    /// Engine-neutral semantic role this component plays in package policy
    /// (for example `plugin`, `script`, `loader`, `loader-content`). The host
    /// queries rules by role instead of naming a component family.
    pub(crate) role: Option<String>,
    /// Optional package-authored report note for the detected candidate.
    pub(crate) note: Option<String>,
}

impl PackageComponentRule
{
    /// The rule as the detection of content reads it, the same for a shared component and for one
    /// of a game. `None` when the id is no component key.
    pub(crate) fn recognition_rule(&self) -> Option<ComponentRule>
    {
        return Some(ComponentRule {
            component: Component::from_key(self.id.as_str())?,
            contains: self.contains.clone(),
            prefixes: self.prefixes.clone(),
            suffixes: self.suffixes.clone(),
            strategy: self.strategy.clone(),
            route: self.route,
            top_root: self.top_root,
            root_only: self.root_only,
            role: self.role.clone(),
            note: self.note.clone(),
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ComponentsSpec
{
    pub(crate) rules: Vec<PackageComponentRule>,
}

impl LoadedPackage
{
    /// The components this package names for the mods of every game: none when it belongs to a
    /// game, whose mods alone it describes.
    pub(crate) fn shared_components(&self) -> Option<&ComponentsSpec>
    {
        return self.components.as_ref().filter(|_| return !belongs_to_a_game(self));
    }
}

pub(super) fn merge_components_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.components.is_some();
    let mut spec = resolved.components.take().unwrap_or_default();
    let mut ids: BTreeSet<ComponentId> =
        spec.rules.iter().map(|rule| rule.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(components) = &dependency.components else
        {
            continue;
        };
        for rule in &components.rules
        {
            if ids.insert(rule.id.clone())
            {
                spec.rules.push(rule.clone());
            }
        }
    }
    resolved.components = (declared || !spec.rules.is_empty()).then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["component"]),
    (
        "component",
        &[
            "id", "contains", "prefixes", "suffixes", "role", "strategy", "label", "route",
            "source_root", "root_only", "note",
        ],
    ),
];

pub(super) fn parse_components_spec(path: &Path) -> Result<ComponentsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("component").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[component]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut role_owners: BTreeMap<String, ComponentId> = BTreeMap::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), ComponentId> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a component that is not a table", path.display()));
        };
        let id = ComponentId::parse(required_text(table, "id")?)?;
        if !seen.insert(id.as_str().to_string())
        {
            return Err(format!("component `{id}` is declared twice"));
        }
        let read_patterns = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let trimmed = value.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("component `{id}` field `{key}` has an empty pattern"));
                }
                values.push(trimmed);
            }
            return Ok(values);
        };
        let contains = read_patterns("contains")?;
        let prefixes = read_patterns("prefixes")?;
        let suffixes = read_patterns("suffixes")?;
        let role = match table.get("role")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `role` must be a string"));
                };
                let trimmed = text.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                    || trimmed.len() > 64
                    || !trimmed
                        .chars()
                        .all(|character| character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-')
                {
                    return Err(format!(
                        "component `{id}` field `role` value `{text}` must be a lowercase identifier"
                    ));
                }
                Some(trimmed)
            }
        };
        if let Some(role_name) = role.as_deref()
        {
            if let Some(other) = role_owners.get(role_name)
            {
                return Err(format!(
                    "component role `{role_name}` is declared by both `{other}` and `{id}`"
                ));
            }
            role_owners.insert(role_name.to_string(), id.clone());
        }
        if contains.is_empty() && prefixes.is_empty() && suffixes.is_empty() && role.is_none()
        {
            return Err(format!("component `{id}` has no matching rule"));
        }
        let strategy = match table.get("strategy")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `strategy` must be a string"));
                };
                let destination = DestinationId::parse(text)
                    .map_err(|reason| format!("component `{id}` strategy: {reason}"))?;
                let label = match table.get("label")
                {
                    None => destination.as_str().to_string(),
                    Some(label) =>
                    {
                        let Some(label) = label.as_str() else
                        {
                            return Err(format!(
                                "component `{id}` field `label` must be a string"
                            ));
                        };
                        let trimmed = label.trim();
                        if trimmed.is_empty() || trimmed.chars().any(char::is_control)
                        {
                            return Err(format!(
                                "component `{id}` field `label` must be a non-empty single line"
                            ));
                        }
                        trimmed.to_string()
                    }
                };
                Some(TargetStrategy::component(destination, label))
            }
        };
        let route = match table.get("route")
        {
            None => strategy.is_some(),
            Some(value) =>
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err(format!("component `{id}` field `route` must be a boolean"));
                };
                enabled
            }
        };
        if route && strategy.is_none()
        {
            return Err(format!(
                "component `{id}` declares `route = true` without a `strategy`"
            ));
        }
        if table.contains_key("route") && strategy.is_none()
        {
            return Err(format!(
                "component `{id}` declares `route = false` without a `strategy` to turn off"
            ));
        }
        let top_root = match table.get("source_root").and_then(toml::Value::as_str)
        {
            None | Some("parent") => false,
            Some("top") => true,
            Some(other) =>
            {
                return Err(format!(
                    "component `{id}` field `source_root` must be `parent` or `top`, got `{other}`"
                ));
            }
        };
        let root_only = match table.get("root_only")
        {
            None => false,
            Some(value) =>
            {
                let Some(enabled) = value.as_bool() else
                {
                    return Err(format!("component `{id}` field `root_only` must be a boolean"));
                };
                enabled
            }
        };
        let note = match table.get("note")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("component `{id}` field `note` must be a string"));
                };
                Some(text.to_string())
            }
        };
        let rule = PackageComponentRule {
            id,
            contains,
            prefixes,
            suffixes,
            strategy,
            route,
            top_root,
            root_only,
            role,
            note,
        };
        for (descriptor, value) in component_rule_patterns(&rule)
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), rule.id.clone())
            {
                return Err(format!(
                    "component {descriptor} `{value}` is claimed by both `{other}` and `{}`",
                    rule.id
                ));
            }
        }
        rules.push(rule);
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no components", path.display()));
    }
    return Ok(ComponentsSpec { rules });
}

pub(super) fn component_rule_patterns(rule: &PackageComponentRule) -> Vec<(&'static str, String)>
{
    let mut patterns = Vec::new();
    for value in &rule.contains
    {
        patterns.push(("contains", value.clone()));
    }
    for value in &rule.prefixes
    {
        patterns.push(("prefix", value.clone()));
    }
    for value in &rule.suffixes
    {
        patterns.push(("suffix", value.clone()));
    }
    return patterns;
}
