//! `dependencies.toml`: the tools and loaders mods of the game rely on.

use super::{KnownFields, LoadedPackage, optional_string_list, parse_known_fields, required_text};
use crate::prelude::*;

/// One detection-only runtime dependency a package declares in
/// `dependencies.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct DependencySpec
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) files: Vec<String>,
    pub(crate) folders: Vec<String>,
    pub(crate) optional: bool,
    pub(crate) required_by: Vec<String>,
    pub(crate) notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct DependenciesSpec
{
    pub(crate) dependencies: Vec<DependencySpec>,
}

pub(super) fn merge_dependencies_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.dependencies.is_some();
    let mut spec = resolved.dependencies.take().unwrap_or_default();
    let mut ids: BTreeSet<String> = spec
        .dependencies
        .iter()
        .map(|dependency| dependency.id.clone())
        .collect();
    for dependency in dependencies
    {
        let Some(dependencies) = &dependency.dependencies else
        {
            continue;
        };
        for entry in &dependencies.dependencies
        {
            if ids.insert(entry.id.clone())
            {
                spec.dependencies.push(entry.clone());
            }
        }
    }
    resolved.dependencies =
        (declared || !spec.dependencies.is_empty()).then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["dependency"]),
    ("dependency", &["id", "name", "files", "folders", "optional", "required_by", "notes"]),
];

pub(super) fn parse_dependencies_spec(path: &Path) -> Result<DependenciesSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("dependency").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[dependency]] entries", path.display()));
    };
    let mut dependencies = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a dependency that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.trim().to_string();
        if id.is_empty() || id.len() > 64 || !id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
        {
            return Err(format!("{} dependency id `{id}` is not a safe id", path.display()));
        }
        if !seen.insert(id.clone())
        {
            return Err(format!("dependency `{id}` is declared twice"));
        }
        let name = required_text(table, "name")?.trim().to_string();
        if name.is_empty()
        {
            return Err(format!("dependency `{id}` name must not be empty"));
        }
        let files = optional_string_list(table, "files")?;
        let folders = optional_string_list(table, "folders")?;
        if files.is_empty() && folders.is_empty()
        {
            return Err(format!("dependency `{id}` must declare files or folders"));
        }
        let optional = match table.get("optional")
        {
            None => false,
            Some(value) =>
            {
                let Some(flag) = value.as_bool() else
                {
                    return Err(format!("dependency `{id}` field `optional` must be a boolean"));
                };
                flag
            }
        };
        let required_by = optional_string_list(table, "required_by")?;
        let notes = match table.get("notes")
        {
            None => String::new(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("dependency `{id}` field `notes` must be a string"));
                };
                text.to_string()
            }
        };
        dependencies.push(DependencySpec {
            id,
            name,
            files,
            folders,
            optional,
            required_by,
            notes,
        });
    }
    if dependencies.is_empty()
    {
        return Err(format!("{} declares no dependencies", path.display()));
    }
    return Ok(DependenciesSpec { dependencies });
}
