//! `tool-package.toml`: the packages a modding tool applies by itself, such as those of an archive
//! editor. The host reads what one would write and can write a new one; the module of the package
//! that has this file knows the format.

use super::{
    ExternalPluginSpec, KnownFields, LoadedPackage, PackageOutcome, optional_string_list, parse_known_fields, required_text,
    validate_discovery_name,
};
use crate::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolPackageSpec
{
    /// What the tool is called.
    pub tool: String,
    /// The extension of its packages, in lower case and without the dot.
    pub extension: String,
    /// The file of a package that says what it writes.
    pub manifest: String,
    /// The folder of a new package that holds the files it adds.
    pub content_folder: String,
    /// The files a new package has beside its manifest and that folder.
    pub other_files: Vec<String>,
    /// The module that reads and writes the format.
    pub plugin: ExternalPluginSpec,
}

impl ToolPackageSpec
{
    /// How the program names one of these packages: `ToolName package (.ext)`.
    #[must_use]
    pub fn label(&self) -> String
    {
        return format!("{} package (.{})", self.tool, self.extension);
    }

    /// Every entry a package written by the manager has at its top.
    pub fn written_entries(&self) -> impl Iterator<Item = &str>
    {
        return [self.content_folder.as_str(), self.manifest.as_str()]
            .into_iter()
            .chain(self.other_files.iter().map(String::as_str));
    }
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["package"]),
    ("package", &["tool", "extension", "manifest", "content_folder", "other_files"]),
];

/// Read the file at `path` of a package whose modules are `plugins`: one of them has to know the format.
pub(super) fn parse_tool_package_spec(path: &Path, plugins: &[ExternalPluginSpec]) -> Result<ToolPackageSpec, String>
{
    let fields = parse_tool_package_fields(path)?;
    let operation = crate::PluginOperation::ToolPackage;
    let plugin = plugins
        .iter()
        .find(|plugin| return plugin.declares_operation(operation))
        .ok_or_else(|| {
            return format!("{} needs a plugin of the same package with the operation `{operation}`", path.display());
        })?
        .clone();
    return Ok(ToolPackageSpec {
        tool: fields.tool,
        extension: fields.extension,
        manifest: fields.manifest,
        content_folder: fields.content_folder,
        other_files: fields.other_files,
        plugin,
    });
}

/// What the file itself says.
pub(super) struct ToolPackageFields
{
    tool: String,
    extension: String,
    manifest: String,
    content_folder: String,
    other_files: Vec<String>,
}

pub(super) fn parse_tool_package_fields(path: &Path) -> Result<ToolPackageFields, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let table = root
        .get("package")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| return format!("{} must have a [package] table", path.display()))?;
    let entry_name = |field: &str| -> Result<String, String> {
        let name = required_text(table, field)?;
        validate_discovery_name(&format!("tool package {field}"), name)?;
        return Ok(name.to_string());
    };
    let extension = required_text(table, "extension")?.trim_start_matches('.').to_ascii_lowercase();
    if extension.is_empty() || !extension.chars().all(|character| return character.is_ascii_alphanumeric())
    {
        return Err(format!("{} field `package.extension` is not a file extension", path.display()));
    }
    let other_files = optional_string_list(table, "other_files")?;
    for name in &other_files
    {
        validate_discovery_name("tool package other_files", name)?;
    }
    return Ok(ToolPackageFields {
        tool: required_text(table, "tool")?.to_string(),
        extension,
        manifest: entry_name("manifest")?,
        content_folder: entry_name("content_folder")?,
        other_files,
    });
}

/// The tool packages the loaded packages know, for a file that belongs to no game yet.
#[must_use]
pub fn tool_package_specs() -> Vec<ToolPackageSpec>
{
    let mut specs: Vec<ToolPackageSpec> = Vec::new();
    let packages = super::platform_packages();
    for record in packages.iter().flat_map(|packages| return packages.records())
    {
        if let PackageOutcome::Loaded(package) = &record.outcome
            && let Some(spec) = &package.tool_package
            && !specs.contains(spec)
        {
            specs.push(spec.clone());
        }
    }
    return specs;
}

/// A game has the tool of a package it depends on.
pub(super) fn merge_tool_package_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    if resolved.tool_package.is_none()
    {
        resolved.tool_package = dependencies.iter().find_map(|dependency| return dependency.tool_package.clone());
    }
}
