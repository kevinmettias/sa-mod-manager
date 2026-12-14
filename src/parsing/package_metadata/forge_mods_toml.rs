//! Forge/NeoForge `mods.toml` reader: a small TOML subset for `[[mods]]` and `[[dependencies.<owner>]]` tables.

use super::{PackageMetadata, BTreeMap, DeclaredDependency};

/// A quoted TOML value is wrapped in a matching pair of quotes.
pub(super) const QUOTE_PAIR_BYTES: usize = 2;

/// A deliberately small TOML reader for Forge/NeoForge `mods.toml`: it reads
/// `[[mods]]`, `[[dependencies.<owner>]]` and their scalar keys. Anything more
/// exotic is ignored rather than guessed at.
pub(super) fn parse_forge_metadata(text: &str, source: &str, format: &str) -> Option<PackageMetadata>
{
    #[derive(PartialEq)]
    enum Section
    {
        None,
        Mods,
        Dependencies,
    }

    let mut section = Section::None;
    let mut id = None;
    let mut name = None;
    let mut version = None;
    let mut description = None;
    let mut authors = None;
    let mut logo = None;
    let mut current_dependency: Option<BTreeMap<String, String>> = None;
    let mut dependencies_raw: Vec<BTreeMap<String, String>> = Vec::new();
    for raw in text.lines()
    {
        let line = raw.split('#').next().unwrap_or_default().trim();
        if line.is_empty()
        {
            continue;
        }
        if line.starts_with("[[")
        {
            if let Some(dependency) = current_dependency.take()
            {
                dependencies_raw.push(dependency);
            }
            if line.starts_with("[[mods]]")
            {
                section = Section::Mods;
            }
            else if line.starts_with("[[dependencies.")
            {
                section = Section::Dependencies;
                current_dependency = Some(BTreeMap::new());
            }
            else
            {
                section = Section::None;
            }
            continue;
        }
        if line.starts_with('[')
        {
            if let Some(dependency) = current_dependency.take()
            {
                dependencies_raw.push(dependency);
            }
            section = Section::None;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = unquote_toml(value.trim());
        match section
        {
            Section::Mods => match key
            {
                "modId" if id.is_none() => id = Some(value),
                "displayName" if name.is_none() => name = Some(value),
                "version" if version.is_none() => version = Some(value),
                "description" if description.is_none() => description = Some(value),
                "authors" if authors.is_none() => authors = toml_list_text(&value),
                "logoFile" if logo.is_none() => logo = Some(value),
                _ => {}
            },
            Section::Dependencies => {
                if let Some(dependency) = current_dependency.as_mut()
                {
                    dependency.insert(key.to_string(), value);
                }
            }
            Section::None => {}
        }
    }
    if let Some(dependency) = current_dependency.take()
    {
        dependencies_raw.push(dependency);
    }
    let mut dependencies = Vec::new();
    for dependency in dependencies_raw
    {
        let Some(dependency_id) = dependency.get("modId").cloned() else {
            continue;
        };
        // NeoForge names the role with `type` (required, optional,
        // incompatible, discouraged) where Forge uses `mandatory`.
        let role = dependency.get("type").map(|value| value.to_ascii_lowercase());
        let mandatory = match role.as_deref()
        {
            Some("optional" | "discouraged") => false,
            Some(_) => true,
            None => dependency
                .get("mandatory")
                .map(|value| value.eq_ignore_ascii_case("true"))
                .unwrap_or(true),
        };
        let ordering = dependency
            .get("ordering")
            .map(|value| value.to_ascii_uppercase())
            .unwrap_or_default();
        let kind = if role.as_deref() == Some("incompatible")
        {
            "conflicts"
        }
        else if role.as_deref() == Some("discouraged")
        {
            // A warning in NeoForge, never a hard conflict; recorded, but no
            // evaluator kind acts on it.
            "discourages"
        }
        else if !mandatory
        {
            "suggests"
        }
        else if ordering == "BEFORE"
        {
            "before"
        }
        else if ordering == "AFTER"
        {
            "after"
        }
        else
        {
            "requires"
        };
        dependencies.push(DeclaredDependency {
            id: dependency_id,
            version: dependency.get("versionRange").cloned(),
            kind: kind.to_string(),
            mandatory,
        });
    }
    if id.is_none() && dependencies.is_empty()
    {
        return None;
    }
    return Some(PackageMetadata {
        source: source.to_string(),
        format: format.to_string(),
        id,
        name,
        version,
        description,
        author: authors,
        dependencies,
        screenshot: logo,
    });
}

pub(super) fn toml_list_text(value: &str) -> Option<String>
{
    let trimmed = value.trim();
    if !(trimmed.starts_with('[') && trimmed.ends_with(']'))
    {
        let single = unquote_toml(trimmed);
        return if single.trim().is_empty() { None } else { Some(single) };
    }
    let inner = &trimmed[1..trimmed.len().saturating_sub(1)];
    let items: Vec<String> = inner
        .split(',')
        .map(unquote_toml)
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    return if items.is_empty() {
        None
    } else {
        Some(items.join(", "))
    };
}

pub(super) fn unquote_toml(value: &str) -> String
{
    let trimmed = value.trim();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if trimmed.len() >= QUOTE_PAIR_BYTES
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        return trimmed[1..trimmed.len() - 1].to_string();
    }
    return trimmed.to_string();
}
