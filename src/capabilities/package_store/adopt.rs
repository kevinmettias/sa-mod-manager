//! `adopt.toml`: how to take over an install that was modded by hand.

use super::{
    KnownFields, LoadedPackage, optional_string_list, parse_known_fields, required_text,
    validate_relative_destination,
};
use crate::prelude::*;

/// One runtime file an adopted profile keeps visible, labelled for the report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AdoptBootstrapItem
{
    pub(crate) label: String,
    pub(crate) path: String,
}

/// How a package's live game folder is adopted in place: game-relative loose
/// folders and runtime files reported as already present.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(crate) struct AdoptSpec
{
    /// `loose` (folder trees), `modloader` (ModLoader sandbox adoption) or
    /// `mods-tree` (a `Mods/` folder tree plus runtime patch content).
    // typed-selection: style
    pub(crate) style: Option<AdoptStyle>,
    /// Package shape written on an adopted local mod config.
    pub(crate) shape: Option<PackageShape>,
    pub(crate) folders: Vec<String>,
    /// Root folder names for a `mods-tree` layout (for example `Mods`, `mods`).
    pub(crate) mods_folders: Vec<String>,
    pub(crate) bootstrap: Vec<AdoptBootstrapItem>,
    /// Folder names that are a runtime patch's own core content rather than
    /// user mods.
    pub(crate) runtime_patch_names: Vec<String>,
    pub(crate) runtime_patch_prefixes: Vec<String>,
    /// ModLoader child folders adoption ignores as runtime content.
    pub(crate) ignored_folders: Vec<String>,
    /// Game-relative folders reported as bootstrap inventory when present.
    pub(crate) bootstrap_folders: Vec<String>,
    /// Root ASI file names reported as runtime bootstrap rather than user mods.
    pub(crate) runtime_files: Vec<String>,
    /// Game-relative direct edits listed by adoption without attribution.
    pub(crate) direct_paths: Vec<String>,
    /// Folder whose game-tree file list adoption counts (for example `CLEO`).
    pub(crate) counted_folder: Option<String>,
    /// Package-specific warnings reported by loose-folder adoption.
    pub(crate) warnings: Vec<String>,
}

pub(super) fn merge_adopt_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.adopt.is_some();
    let mut spec = resolved.adopt.take().unwrap_or_default();
    for dependency in dependencies
    {
        let Some(adopt) = &dependency.adopt else
        {
            continue;
        };
        if spec.style.is_none()
        {
            spec.style = adopt.style;
        }
        if spec.shape.is_none()
        {
            spec.shape = adopt.shape.clone();
        }
        for folder in &adopt.folders
        {
            if !spec.folders.contains(folder)
            {
                spec.folders.push(folder.clone());
            }
        }
        for folder in &adopt.mods_folders
        {
            if !spec.mods_folders.contains(folder)
            {
                spec.mods_folders.push(folder.clone());
            }
        }
        for item in &adopt.bootstrap
        {
            if !spec.bootstrap.iter().any(|known| known.path == item.path)
            {
                spec.bootstrap.push(item.clone());
            }
        }
        for name in &adopt.runtime_patch_names
        {
            if !spec.runtime_patch_names.contains(name)
            {
                spec.runtime_patch_names.push(name.clone());
            }
        }
        for prefix in &adopt.runtime_patch_prefixes
        {
            if !spec.runtime_patch_prefixes.contains(prefix)
            {
                spec.runtime_patch_prefixes.push(prefix.clone());
            }
        }
        for folder in &adopt.ignored_folders
        {
            if !spec.ignored_folders.contains(folder)
            {
                spec.ignored_folders.push(folder.clone());
            }
        }
        for folder in &adopt.bootstrap_folders
        {
            if !spec.bootstrap_folders.contains(folder)
            {
                spec.bootstrap_folders.push(folder.clone());
            }
        }
        for name in &adopt.runtime_files
        {
            if !spec.runtime_files.contains(name)
            {
                spec.runtime_files.push(name.clone());
            }
        }
        for path in &adopt.direct_paths
        {
            if !spec.direct_paths.contains(path)
            {
                spec.direct_paths.push(path.clone());
            }
        }
        if spec.counted_folder.is_none()
        {
            spec.counted_folder = adopt.counted_folder.clone();
        }
        for warning in &adopt.warnings
        {
            if !spec.warnings.contains(warning)
            {
                spec.warnings.push(warning.clone());
            }
        }
    }
    resolved.adopt = (declared
        || spec.style.is_some()
        || !spec.folders.is_empty()
        || !spec.mods_folders.is_empty()
        || !spec.bootstrap.is_empty()
        || !spec.runtime_patch_names.is_empty()
        || !spec.runtime_patch_prefixes.is_empty()
        || !spec.ignored_folders.is_empty()
        || !spec.bootstrap_folders.is_empty()
        || !spec.runtime_files.is_empty()
        || !spec.direct_paths.is_empty()
        || spec.counted_folder.is_some()
        || !spec.warnings.is_empty())
    .then_some(spec);
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["adopt"]),
    (
        "adopt",
        &[
            "style", "shape", "folders", "mods_folders", "bootstrap", "runtime_patch_names",
            "runtime_patch_prefixes", "ignored_folders", "bootstrap_folders", "runtime_files",
            "direct_paths", "counted_folder", "warnings",
        ],
    ),
    ("adopt.bootstrap", &["label", "path"]),
];

pub(super) fn parse_adopt_spec(path: &Path) -> Result<AdoptSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(table) = root.get("adopt").and_then(toml::Value::as_table) else
    {
        return Err(format!("{} must have an [adopt] table", path.display()));
    };
    let style = match table.get("style")
    {
        None => AdoptStyle::Loose,
        Some(value) =>
        {
            let Some(style) = value.as_str() else
            {
                return Err("field `adopt.style` must be a string".to_string());
            };
            let Some(selected) = AdoptStyle::from_id(style.trim()) else
            {
                let known: Vec<&str> = AdoptStyle::ALL
                    .iter()
                    .map(|style| style.id())
                    .collect();
                return Err(format!(
                    "adopt style `{style}` is not supported (known styles: {})",
                    known.join(", ")
                ));
            };
            selected
        }
    };
    let shape = match table.get("shape")
    {
        None => None,
        Some(value) =>
        {
            let Some(text) = value.as_str() else
            {
                return Err("field `adopt.shape` must be a string".to_string());
            };
            Some(
                PackageShape::parse(text.trim())
                    .map_err(|reason| format!("adopt shape: {reason}"))?,
            )
        }
    };
    let folders = optional_string_list(table, "folders")?;
    for folder in &folders
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed.split('/').any(|part| part.is_empty() || part == "..")
            || folder.contains('\\')
        {
            return Err(format!("adopt folder `{folder}` must be a relative game folder"));
        }
    }
    let mods_folders: Vec<String> = optional_string_list(table, "mods_folders")?
        .into_iter()
        .map(|folder| folder.trim_matches('/').to_string())
        .filter(|folder| !folder.is_empty())
        .collect();
    for folder in &mods_folders
    {
        let trimmed = folder.trim_matches('/');
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed.split('/').any(|part| part.is_empty() || part == "..")
            || folder.contains('\\')
        {
            return Err(format!("adopt mods_folders entry `{folder}` must be a relative game folder"));
        }
    }
    let mut bootstrap = Vec::new();
    if let Some(entries) = table.get("bootstrap")
    {
        let Some(entries) = entries.as_array() else
        {
            return Err("field `adopt.bootstrap` must be an array of tables".to_string());
        };
        for entry in entries
        {
            let Some(entry) = entry.as_table() else
            {
                return Err("adopt.bootstrap entries must be tables".to_string());
            };
            let label = required_text(entry, "label")?.to_string();
            let item_path = required_text(entry, "path")?.to_string();
            validate_relative_destination("adopt item", &item_path)?;
            if item_path.trim_matches('/').is_empty() || item_path.trim_matches('/') == "."
            {
                return Err(format!("adopt item `{label}` path must name a file or folder"));
            }
            bootstrap.push(AdoptBootstrapItem {
                label,
                path: item_path.replace('\\', "/"),
            });
        }
    }
    let runtime_patch_names: Vec<String> = optional_string_list(table, "runtime_patch_names")?
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let runtime_patch_prefixes: Vec<String> =
        optional_string_list(table, "runtime_patch_prefixes")?
            .into_iter()
            .map(|prefix| prefix.trim().to_lowercase())
            .filter(|prefix| !prefix.is_empty())
            .collect();
    let ignored_folders: Vec<String> = optional_string_list(table, "ignored_folders")?
        .into_iter()
        .map(|folder| folder.trim().to_lowercase())
        .filter(|folder| !folder.is_empty())
        .collect();
    let bootstrap_folders = optional_string_list(table, "bootstrap_folders")?;
    for folder in &bootstrap_folders
    {
        validate_relative_destination("adopt bootstrap folder", folder)?;
    }
    let runtime_files: Vec<String> = optional_string_list(table, "runtime_files")?
        .into_iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let direct_paths = optional_string_list(table, "direct_paths")?;
    for path in &direct_paths
    {
        validate_relative_destination("adopt direct path", path)?;
    }
    let counted_folder = match table.get("counted_folder")
    {
        None => None,
        Some(value) =>
        {
            let Some(folder) = value.as_str() else
            {
                return Err("field `adopt.counted_folder` must be a string".to_string());
            };
            let folder = folder.trim().trim_matches('/').to_string();
            if folder.is_empty()
                || folder == "."
                || folder.split('/').any(|part| part.is_empty() || part == "..")
            {
                return Err(format!("adopt counted_folder `{folder}` must be a relative game folder"));
            }
            Some(folder)
        }
    };
    let warnings: Vec<String> = optional_string_list(table, "warnings")?
        .into_iter()
        .map(|warning| warning.trim().to_string())
        .filter(|warning| !warning.is_empty())
        .collect();
    if style == AdoptStyle::Loose && folders.is_empty() && bootstrap.is_empty()
    {
        return Err("loose adopt capability must declare `folders` or `bootstrap`".to_string());
    }
    return Ok(AdoptSpec {
        style: Some(style),
        shape,
        folders,
        mods_folders,
        bootstrap,
        runtime_patch_names,
        runtime_patch_prefixes,
        ignored_folders,
        bootstrap_folders,
        runtime_files,
        direct_paths,
        counted_folder,
        warnings,
    });
}
