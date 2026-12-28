//! `categories.toml`: how a package groups the files of a mod for display.

use super::{
    KnownFields, content_viewers, optional_bool_flag, optional_extension_vocabulary,
    optional_string_list, parse_known_fields, required_text,
};
use crate::prelude::*;

/// Package-declared content categories from `categories.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ContentCategoriesSpec
{
    pub rules: Vec<ContentCategoryRule>,
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["category", "viewer"]),
    (
        "category",
        &[
            "id", "label", "short_label", "description", "match_kinds", "match_roles",
            "match_any_segment_roles", "match_extensions", "match_folders", "fallback",
            "capabilities", "viewer",
        ],
    ),
    ("viewer", &content_viewers::VIEWER_FIELDS),
    ("viewer.section", &content_viewers::SECTION_FIELDS),
    ("viewer.section.columns", &content_viewers::COLUMN_FIELDS),
];

pub(super) fn parse_content_categories_spec(path: &Path) -> Result<ContentCategoriesSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("category").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[category]] entries", path.display()));
    };
    let viewers = content_viewers::DeclaredViewers::parse(path, &root)?;
    let mut rules = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<ContentCategory> = BTreeSet::new();
    let mut pattern_owners: BTreeMap<(&'static str, String), ContentCategory> = BTreeMap::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a category that is not a table", path.display()));
        };
        let id = ContentCategory::parse(required_text(table, "id")?)
            .map_err(|reason| format!("category {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("category `{id}` is declared twice"));
        }
        let label = required_text(table, "label")?.trim().to_string();
        if label.is_empty()
        {
            return Err(format!("category `{id}` label must not be empty"));
        }
        let short_label = match table.get("short_label")
        {
            None => label.clone(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("category `{id}` short_label must be a string"));
                };
                text.trim().to_string()
            }
        };
        let description = match table.get("description")
        {
            None => String::new(),
            Some(value) =>
            {
                let Some(text) = value.as_str() else
                {
                    return Err(format!("category `{id}` description must be a string"));
                };
                text.trim().to_string()
            }
        };
        let viewer = viewers.for_category(id.as_str(), table)?;
        let capabilities = content_viewers::category_capabilities(id.as_str(), table)?;
        let read_lower = |key: &str| -> Result<Vec<String>, String> {
            let mut values = Vec::new();
            for value in optional_string_list(table, key)?
            {
                let trimmed = value.trim().to_ascii_lowercase();
                if trimmed.is_empty()
                {
                    return Err(format!("category `{id}` field `{key}` has an empty value"));
                }
                values.push(trimmed);
            }
            return Ok(values);
        };
        let match_kinds = read_lower("match_kinds")?;
        let match_roles = read_lower("match_roles")?;
        let match_any_segment_roles = read_lower("match_any_segment_roles")?;
        let match_extensions = optional_extension_vocabulary(table, path, "match_extensions")?;
        let mut match_folders = Vec::new();
        for folder in optional_string_list(table, "match_folders")?
        {
            let trimmed = folder.trim().trim_matches('/').to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.contains('/')
            {
                return Err(format!(
                    "category `{id}` match folder `{folder}` must be one folder name"
                ));
            }
            match_folders.push(trimmed);
        }
        let fallback = optional_bool_flag(table, "fallback")?;
        if match_kinds.is_empty()
            && match_roles.is_empty()
            && match_any_segment_roles.is_empty()
            && match_extensions.is_empty()
            && match_folders.is_empty()
            && !fallback
        {
            return Err(format!(
                "category `{id}` must declare match rules or fallback = true"
            ));
        }
        let mut patterns: Vec<(&'static str, String)> = Vec::new();
        for capability in &capabilities
        {
            patterns.push(("capability", capability.id().to_string()));
        }
        for kind in &match_kinds
        {
            patterns.push(("match kind", kind.clone()));
        }
        for role in &match_roles
        {
            patterns.push(("match role", role.clone()));
        }
        for role in &match_any_segment_roles
        {
            patterns.push(("match any segment role", role.clone()));
        }
        for extension in &match_extensions
        {
            patterns.push(("match extension", extension.clone()));
        }
        for folder in &match_folders
        {
            patterns.push(("match folder", folder.clone()));
        }
        for (descriptor, value) in patterns
        {
            if let Some(other) = pattern_owners.insert((descriptor, value.clone()), id.clone())
            {
                return Err(format!(
                    "category {descriptor} `{value}` is claimed by both `{other}` and `{id}`"
                ));
            }
        }
        rules.push(ContentCategoryRule {
            id,
            label,
            short_label,
            description,
            viewer,
            capabilities,
            match_kinds,
            match_roles,
            match_any_segment_roles,
            match_extensions,
            match_folders,
            fallback,
        });
    }
    if rules.is_empty()
    {
        return Err(format!("{} declares no categories", path.display()));
    }
    let fallback_count = rules.iter().filter(|rule| return rule.fallback).count();
    if fallback_count > 1
    {
        return Err(format!("{} declares more than one fallback category", path.display()));
    }
    if let Some(index) = rules.iter().position(|rule| return rule.fallback)
        && index.saturating_add(1) != rules.len()
    {
        return Err(format!(
            "{} fallback category must be the last category",
            path.display()
        ));
    }
    return Ok(ContentCategoriesSpec { rules });
}
