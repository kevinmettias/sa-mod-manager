//! `graphics-overlays.toml`: the files of tools that change the picture of any game from beside its
//! executable.

use super::{KnownFields, optional_string_list, parse_known_fields, required_text, validate_discovery_name};
use crate::prelude::*;

/// One such tool. File, folder and extension names are matched without regard to case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphicsOverlay
{
    /// What the tool is called.
    pub name: String,
    /// Its settings files, by name.
    pub settings_files: Vec<String>,
    /// What the names of its other files beside the executable start with.
    pub file_prefix: Option<String>,
    /// The extensions of those files, in lower case.
    pub file_extensions: Vec<String>,
    /// A folder it reads whole, by this name, from beside the executable.
    pub folder: Option<String>,
    /// Where it keeps its shaders, when it has a folder for them.
    pub shaders: Option<ShaderFolder>,
}

/// The shader folder of a tool, beside the executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderFolder
{
    pub folder: String,
    /// The folders inside it that a shader package often has at its own top.
    pub parts: Vec<String>,
    /// The extensions that make a package one with shaders, in lower case.
    pub extensions: Vec<String>,
}

impl GraphicsOverlay
{
    /// Whether `name` is a file this tool reads from beside the executable.
    #[must_use]
    pub fn has_file(&self, name: &str) -> bool
    {
        if self.settings_files.iter().any(|known| return known.eq_ignore_ascii_case(name))
        {
            return true;
        }
        let lower = name.to_ascii_lowercase();
        let (Some(prefix), Some((stem, extension))) = (&self.file_prefix, lower.rsplit_once('.')) else
        {
            return false;
        };
        return stem.starts_with(prefix.as_str()) && self.file_extensions.iter().any(|known| return known == extension);
    }
}

impl ShaderFolder
{
    /// Whether the file at `path` is a shader.
    #[must_use]
    pub fn has_shader(&self, path: &str) -> bool
    {
        let lower = path.to_ascii_lowercase();
        return lower
            .rsplit_once('.')
            .is_some_and(|(_, extension)| return self.extensions.iter().any(|known| return known == extension));
    }
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["overlay"]),
    (
        "overlay",
        &[
            "name", "settings_files", "file_prefix", "file_extensions", "folder", "shader_folder", "shader_parts",
            "shader_extensions",
        ],
    ),
];

pub(super) fn parse_graphics_overlays(path: &Path) -> Result<Vec<GraphicsOverlay>, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let entries = root
        .get("overlay")
        .and_then(toml::Value::as_array)
        .filter(|entries| return !entries.is_empty())
        .ok_or_else(|| return format!("{} must have [[overlay]] entries", path.display()))?;
    return entries
        .iter()
        .map(|entry| {
            let table = entry
                .as_table()
                .ok_or_else(|| return format!("{} has an overlay that is not a table", path.display()))?;
            return parse_overlay(table);
        })
        .collect();
}

fn parse_overlay(table: &toml::Table) -> Result<GraphicsOverlay, String>
{
    let name = required_text(table, "name")?.to_string();
    let file_prefix = optional_name(table, "file_prefix")?.map(|prefix| return prefix.to_ascii_lowercase());
    let file_extensions = extensions(table, "file_extensions")?;
    if file_prefix.is_some() == file_extensions.is_empty()
    {
        return Err(format!("overlay `{name}`: `file_prefix` and `file_extensions` belong together"));
    }
    let shader_parts = names(table, "shader_parts")?;
    let shader_extensions = extensions(table, "shader_extensions")?;
    let shaders = match optional_name(table, "shader_folder")?
    {
        Some(_) if shader_extensions.is_empty() =>
        {
            return Err(format!("overlay `{name}`: a `shader_folder` needs `shader_extensions`"));
        }
        Some(folder) => Some(ShaderFolder { folder, parts: shader_parts, extensions: shader_extensions }),
        None if !shader_parts.is_empty() || !shader_extensions.is_empty() =>
        {
            return Err(format!("overlay `{name}`: shader fields need a `shader_folder`"));
        }
        None => None,
    };
    return Ok(GraphicsOverlay {
        settings_files: names(table, "settings_files")?,
        file_prefix,
        file_extensions,
        folder: optional_name(table, "folder")?,
        shaders,
        name,
    });
}

/// The names of a list, each one file or folder without a path.
fn names(table: &toml::Table, field: &str) -> Result<Vec<String>, String>
{
    let names = optional_string_list(table, field)?;
    for name in &names
    {
        validate_discovery_name(&format!("overlay {field}"), name)?;
    }
    return Ok(names);
}

fn optional_name(table: &toml::Table, field: &str) -> Result<Option<String>, String>
{
    if !table.contains_key(field)
    {
        return Ok(None);
    }
    let name = required_text(table, field)?;
    validate_discovery_name(&format!("overlay {field}"), name)?;
    return Ok(Some(name.to_string()));
}

fn extensions(table: &toml::Table, field: &str) -> Result<Vec<String>, String>
{
    return Ok(names(table, field)?
        .iter()
        .map(|extension| return extension.trim_start_matches('.').to_ascii_lowercase())
        .collect());
}
