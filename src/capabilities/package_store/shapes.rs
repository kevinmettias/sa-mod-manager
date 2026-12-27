//! `shapes.toml`: the folder layouts a mod for the game may arrive in.

use super::plugin_scope::belongs_to_a_game;
use super::{
    KnownFields, LoadedPackage, PackageOutcome, PackageSet, optional_bool_flag,
    optional_extension_vocabulary, optional_string_list, parse_known_fields, required_text,
    validate_folder_name,
};
use crate::prelude::*;
use std::cmp::Reverse;

/// Package-shape classification rules declared in `shapes.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct ShapesSpec
{
    pub(crate) content_extensions: Vec<String>,
    pub(crate) rules: Vec<PackageShapeRule>,
}

impl PackageSet
{
    /// The shapes a mod for the game `package` describes may have, in the order they are tried: the
    /// ones of that game, then the ones shared packages add for every game. Without a package only
    /// the shared ones. The shapes of another game never apply.
    ///
    /// Among the shared ones a package goes before the packages it depends on, a shape that any mod
    /// with one top folder has goes after the ones that look closer, and the fallback is the last.
    pub(crate) fn shape_rules(&self, package: Option<&LoadedPackage>) -> Vec<PackageShapeRule>
    {
        let mut shared: Vec<(usize, &PackageShapeRule)> = Vec::new();
        for record in self.records()
        {
            let PackageOutcome::Loaded(package) = &record.outcome else
            {
                continue;
            };
            if let Some(spec) = package.shapes.as_ref().filter(|_| return !belongs_to_a_game(package))
            {
                let depth = self.dependency_depth(&record.id);
                shared.extend(spec.rules.iter().map(|rule| return (depth, rule)));
            }
        }
        // A stable sort: the shapes of one package otherwise keep the order of its file.
        shared.sort_by_key(|(depth, rule)| {
            return (rule.kind == PackageShapeRuleKind::SingleTopFolder, Reverse(*depth));
        });
        let own = package.and_then(|package| return package.shapes.as_ref());
        let mut rules: Vec<PackageShapeRule> =
            own.map(|spec| return spec.rules.clone()).unwrap_or_default();
        for (_, rule) in shared
        {
            if !rules.iter().any(|known| return known.id == rule.id)
            {
                rules.push(rule.clone());
            }
        }
        rules.sort_by_key(|rule| return rule.kind == PackageShapeRuleKind::Fallback);
        return rules;
    }
}

/// Give `resolved` the shapes of the games it builds on, behind its own. The shapes of shared
/// dependencies apply to it as to every game.
pub(super) fn merge_shapes_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    for spec in dependencies
        .iter()
        .filter(|dependency| return belongs_to_a_game(dependency))
        .filter_map(|dependency| return dependency.shapes.as_ref())
    {
        let own = resolved.shapes.get_or_insert_default();
        for rule in &spec.rules
        {
            if !own.rules.iter().any(|known| return known.id == rule.id)
            {
                own.rules.push(rule.clone());
            }
        }
    }
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["content_extensions", "shape"]),
    (
        "shape",
        &[
            "id", "label", "rule", "review_required", "strips_wrapper_source", "role", "extensions",
            "installer_extensions", "folders",
        ],
    ),
];

pub(super) fn parse_shapes_spec(path: &Path) -> Result<ShapesSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let content_extensions =
        optional_extension_vocabulary(&root, path, "content_extensions")?;
    let Some(entries) = root.get("shape").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[shape]] entries", path.display()));
    };
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<PackageShape> = BTreeSet::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), PackageShape> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a shape that is not a table", path.display()));
        };
        let id = PackageShape::parse(required_text(table, "id")?)
            .map_err(|reason| format!("shape {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("shape `{id}` is declared twice"));
        }
        let label = match table.get("label")
        {
            None => id.as_str().to_string(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("shape `{id}` label must be a string"));
                };
                text.trim().to_string()
            }
        };
        let rule_text = required_text(table, "rule")?.trim();
        let Some(kind) = PackageShapeRuleKind::from_id(rule_text) else
        {
            let known: Vec<&str> = PackageShapeRuleKind::ALL
                .iter()
                .map(|kind| return kind.id())
                .collect();
            return Err(format!(
                "shape `{id}` rule `{rule_text}` is not supported (known rules: {})",
                known.join(", ")
            ));
        };
        let review_required = optional_bool_flag(table, "review_required")?;
        let strips_wrapper_source = optional_bool_flag(table, "strips_wrapper_source")?;
        let role = match table.get("role")
        {
            None => None,
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("shape `{id}` role must be a string"));
                };
                let trimmed = text.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("shape `{id}` role must not be empty"));
                }
                Some(trimmed)
            }
        };
        let extensions = optional_extension_vocabulary(table, path, "extensions")?;
        let installer_extensions =
            optional_extension_vocabulary(table, path, "installer_extensions")?;
        let mut folders = Vec::new();
        for folder in optional_string_list(table, "folders")?
        {
            validate_folder_name("shape folder", &folder)?;
            folders.push(folder.to_ascii_lowercase());
        }
        match kind
        {
            PackageShapeRuleKind::InstallerWithoutContent if installer_extensions.is_empty() =>
            {
                return Err(format!(
                    "shape `{id}` rule `{rule_text}` requires installer_extensions"
                ));
            }
            PackageShapeRuleKind::TopFolderRole | PackageShapeRuleKind::RootRole
                if role.is_none() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires role"));
            }
            PackageShapeRuleKind::AnyExtension if extensions.is_empty() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires extensions"));
            }
            PackageShapeRuleKind::TopFolderAny if folders.is_empty() =>
            {
                return Err(format!("shape `{id}` rule `{rule_text}` requires folders"));
            }
            _ =>
            {
            }
        }
        let rule = PackageShapeRule {
            id,
            label,
            kind,
            review_required,
            strips_wrapper_source,
            role,
            extensions,
            folders,
            installer_extensions,
        };
        for (descriptor, value) in shape_rule_patterns(&rule)
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), rule.id.clone())
            {
                return Err(format!(
                    "shape {descriptor} `{value}` is claimed by both `{other}` and `{}`",
                    rule.id
                ));
            }
        }
        rules.push(rule);
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no shapes", path.display()));
    }
    let fallback_count = rules
        .iter()
        .filter(|rule| return rule.kind == PackageShapeRuleKind::Fallback)
        .count();
    if fallback_count > 1
    {
        return Err(format!("{} declares more than one fallback shape", path.display()));
    }
    if let Some(index) = rules
        .iter()
        .position(|rule| return rule.kind == PackageShapeRuleKind::Fallback)
        && index.saturating_add(1) != rules.len()
    {
        return Err(format!("{} fallback shape must be the last shape", path.display()));
    }
    return Ok(ShapesSpec {
        content_extensions,
        rules,
    });
}

pub(super) fn shape_rule_patterns(rule: &PackageShapeRule) -> Vec<(&'static str, String)>
{
    let mut patterns = Vec::new();
    match rule.kind
    {
        PackageShapeRuleKind::InstallerWithoutContent =>
        {
            patterns.push(("installer-without-content", "shape".to_string()));
        }
        PackageShapeRuleKind::TopFolderRole =>
        {
            if let Some(role) = &rule.role
            {
                patterns.push(("top-folder role", role.clone()));
            }
        }
        PackageShapeRuleKind::RootRole =>
        {
            if let Some(role) = &rule.role
            {
                patterns.push(("root role", role.clone()));
            }
        }
        PackageShapeRuleKind::AnyExtension =>
        {
            for extension in &rule.extensions
            {
                patterns.push(("extension", extension.clone()));
            }
        }
        PackageShapeRuleKind::TopFolderAny =>
        {
            for folder in &rule.folders
            {
                patterns.push(("folder", folder.clone()));
            }
        }
        PackageShapeRuleKind::SingleTopFolder =>
        {
            patterns.push(("single-top-folder", "shape".to_string()));
        }
        PackageShapeRuleKind::Fallback =>
        {}
    }
    return patterns;
}

#[cfg(test)]
mod tests;
