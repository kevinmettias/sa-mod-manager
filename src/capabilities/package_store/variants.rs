//! `variants.toml`: the editions of a game and how to tell them apart.

use super::{
    KnownFields, LoadedPackage, optional_string_list, parse_known_fields, required_text,
    string_list, validate_discovery_name,
};
use crate::prelude::*;

/// One launchable variant a package declares: an edition or episode set with
/// its own executable names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct VariantSpec
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) optional_executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
    pub(crate) episode_markers: Vec<VariantEpisodeMarker>,
    pub(crate) requires_file: Option<String>,
    pub(crate) marker_file: Option<String>,
    pub(crate) marker_contains: Option<String>,
    pub(crate) marker_lacks: Option<String>,
}

/// An episode variant selected by a folder present at the game root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct VariantEpisodeMarker
{
    pub(crate) label: String,
    pub(crate) folder: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct VariantsSpec
{
    pub(crate) variants: Vec<VariantSpec>,
}

pub(super) fn merge_variants_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.variants.is_some();
    let mut spec = resolved.variants.take().unwrap_or_default();
    let mut ids: BTreeSet<String> = spec.variants.iter().map(|item| item.id.clone()).collect();
    for dependency in dependencies
    {
        let Some(variants) = &dependency.variants else
        {
            continue;
        };
        for variant in &variants.variants
        {
            if ids.insert(variant.id.clone())
            {
                spec.variants.push(variant.clone());
            }
        }
    }
    resolved.variants = (declared || !spec.variants.is_empty()).then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["variant"]),
    (
        "variant",
        &[
            "id", "display_name", "executables", "optional_executables", "episodes", "episode",
            "requires_file", "marker_file", "marker_contains", "marker_lacks",
        ],
    ),
    ("variant.episode", &["label", "folder"]),
];

pub(super) fn parse_variants_spec(path: &Path) -> Result<VariantsSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("variant").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[variant]] entries", path.display()));
    };
    let mut variants = Vec::with_capacity(entries.len());
    let mut seen: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a variant that is not a table", path.display()));
        };
        let id = required_text(table, "id")?.to_string();
        VariantId::parse(&id).map_err(|reason| format!("variant id: {reason}"))?;
        if !seen.insert(id.clone())
        {
            return Err(format!("variant `{id}` is declared twice"));
        }
        let display_name = required_text(table, "display_name")?.to_string();
        let executables = string_list(table, "executables")?;
        if executables.is_empty()
        {
            return Err(format!("variant `{id}` must name at least one executable"));
        }
        for executable in &executables
        {
            validate_discovery_name("variant executable", executable)?;
        }
        let optional_executables = optional_string_list(table, "optional_executables")?;
        for executable in &optional_executables
        {
            validate_discovery_name("variant executable", executable)?;
        }
        let episodes = optional_string_list(table, "episodes")?;
        let mut episode_markers = Vec::new();
        if let Some(entries) = table.get("episode")
        {
            let Some(entries) = entries.as_array() else
            {
                return Err(format!("variant `{id}` field `episode` must be an array"));
            };
            for entry in entries
            {
                let Some(episode) = entry.as_table() else
                {
                    return Err(format!("variant `{id}` has an episode that is not a table"));
                };
                let label = required_text(episode, "label")?.to_string();
                let folder = required_text(episode, "folder")?.to_string();
                validate_variant_path("variant episode folder", &folder)?;
                episode_markers.push(VariantEpisodeMarker { label, folder });
            }
        }
        let requires_file = optional_variant_path(table, "requires_file")?;
        let marker_file = optional_variant_path(table, "marker_file")?;
        let marker_contains = optional_variant_text(table, "marker_contains")?;
        let marker_lacks = optional_variant_text(table, "marker_lacks")?;
        if (marker_contains.is_some() || marker_lacks.is_some()) && marker_file.is_none()
        {
            return Err(format!(
                "variant `{id}` declares marker content without `marker_file`"
            ));
        }
        variants.push(VariantSpec {
            id,
            display_name,
            executables,
            optional_executables,
            episodes,
            episode_markers,
            requires_file,
            marker_file,
            marker_contains,
            marker_lacks,
        });
    }
    if variants.is_empty()
    {
        return Err(format!("{} declares no variants", path.display()));
    }
    return Ok(VariantsSpec { variants });
}

fn optional_variant_text(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = table.get(key) else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{key}` must be a string"));
    };
    let trimmed = text.trim();
    if trimmed.is_empty()
    {
        return Err(format!("field `{key}` must not be empty"));
    }
    return Ok(Some(trimmed.to_string()));
}

fn optional_variant_path(table: &toml::Table, key: &str) -> Result<Option<String>, String>
{
    let Some(value) = optional_variant_text(table, key)? else
    {
        return Ok(None);
    };
    validate_variant_path(key, &value)?;
    return Ok(Some(value));
}

fn validate_variant_path(what: &str, path: &str) -> Result<(), String>
{
    if path.is_empty()
        || path.contains('\\')
        || path.contains(':')
        || path
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        return Err(format!(
            "{what} `{path}` must be a relative path inside the game root"
        ));
    }
    return Ok(());
}
