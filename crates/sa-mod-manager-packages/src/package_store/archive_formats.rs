//! Which plugin reads and rewrites which archive files: the
//! `archive_extensions` a `[[plugin]]` entry in `plugins.toml` declares with
//! the `archive_format` operation.

use super::{ExternalPluginSpec, PackageOutcome, PackageSet, PluginsSpec, optional_string_list};
use crate::plugin_operations::PluginOperation;
use crate::prelude::*;

const EXTENSIONS_FIELD: &str = "archive_extensions";

/// The archive file extensions one plugin handles, lowercase and without a dot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveFormatSpec
{
    pub plugin: CodecId,
    pub extensions: Vec<String>,
}

/// Read one plugin entry's `archive_extensions`. The operation and the list
/// come together: without the list no archive would ever reach the plugin.
pub(super) fn parse_archive_format(
    table: &toml::Table,
    id: &CodecId,
    operations: &[String],
) -> Result<Option<ArchiveFormatSpec>, String>
{
    let operation = PluginOperation::ArchiveFormat.id();
    let is_declared = operations.iter().any(|declared| return declared == operation);
    let listed = optional_string_list(table, EXTENSIONS_FIELD)?;
    if !is_declared && listed.is_empty()
    {
        return Ok(None);
    }
    if !is_declared
    {
        return Err(format!(
            "plugin `{id}` declares `{EXTENSIONS_FIELD}` without the operation `{operation}`"
        ));
    }
    if listed.is_empty()
    {
        return Err(format!(
            "plugin `{id}` declares the operation `{operation}` and must list the `{EXTENSIONS_FIELD}` it handles"
        ));
    }
    let mut extensions: Vec<String> = Vec::with_capacity(listed.len());
    for value in listed
    {
        let extension = value.trim().trim_start_matches('.').to_ascii_lowercase();
        let is_plain = extension
            .chars()
            .all(|character| return character.is_ascii_alphanumeric() || character == '_' || character == '-');
        if extension.is_empty() || !is_plain
        {
            return Err(format!(
                "plugin `{id}` `{EXTENSIONS_FIELD}` entry `{value}` must be a file extension"
            ));
        }
        if !extensions.contains(&extension)
        {
            extensions.push(extension);
        }
    }
    return Ok(Some(ArchiveFormatSpec { plugin: id.clone(), extensions }));
}

/// Add one plugin's formats to its package's. Two plugins of one package may
/// both read archives, but not the same ones.
pub(super) fn add_package_format(
    formats: &mut Vec<ArchiveFormatSpec>,
    added: ArchiveFormatSpec,
) -> Result<(), String>
{
    for known in formats.iter()
    {
        if let Some(extension) = known.extensions.iter().find(|extension| return added.extensions.contains(extension))
        {
            return Err(format!(
                "archives named `*.{extension}` are claimed by both `{}` and `{}`",
                known.plugin, added.plugin
            ));
        }
    }
    formats.push(added);
    return Ok(());
}

/// The formats a package has with its dependencies': its own claim on an
/// extension replaces theirs. Two dependencies that claim one extension both
/// stay, so that `PluginsSpec::archive_plugin` refuses to choose.
pub(super) fn with_dependency_formats(
    own: &[ArchiveFormatSpec],
    dependencies: &[&PluginsSpec],
) -> Vec<ArchiveFormatSpec>
{
    let claimed: BTreeSet<&String> = own.iter().flat_map(|format| return &format.extensions).collect();
    let mut formats = own.to_vec();
    for format in dependencies.iter().flat_map(|spec| return &spec.archive_formats)
    {
        let extensions: Vec<String> = format
            .extensions
            .iter()
            .filter(|extension| return !claimed.contains(extension))
            .cloned()
            .collect();
        let inherited = ArchiveFormatSpec { plugin: format.plugin.clone(), extensions };
        if !inherited.extensions.is_empty() && !formats.contains(&inherited)
        {
            formats.push(inherited);
        }
    }
    return formats;
}

impl PluginsSpec
{
    /// The plugin that reads and writes archives with this extension.
    // multi-match-resolution: archive extension lookup
    pub fn archive_plugin(&self, extension: &str) -> Result<Option<&ExternalPluginSpec>, AppError>
    {
        let claims: BTreeSet<&str> = self
            .archive_formats
            .iter()
            .filter(|format| return format.extensions.iter().any(|known| return known.eq_ignore_ascii_case(extension)))
            .map(|format| return format.plugin.as_str())
            .collect();
        if claims.len() > 1
        {
            let names: Vec<&str> = claims.into_iter().collect();
            return Err(AppError::Usage(format!(
                "archives named `*.{extension}` are ambiguous: more than one plugin claims them ({})",
                names.join(", ")
            )));
        }
        let Some(claim) = claims.into_iter().next() else
        {
            return Ok(None);
        };
        return Ok(self.plugins.iter().find(|plugin| return plugin.id.as_str() == claim));
    }
}

/// The endings, without a dot, of the archives any of `packages` reads.
pub fn archive_extensions(packages: &PackageSet) -> BTreeSet<String>
{
    return packages
        .records()
        .iter()
        .filter_map(|record| {
            return match &record.outcome
            {
                PackageOutcome::Loaded(package) => package.plugins.as_ref(),
                _ => None,
            };
        })
        .flat_map(|plugins| return &plugins.archive_formats)
        .flat_map(|format| return &format.extensions)
        .map(|extension| return extension.to_ascii_lowercase())
        .collect();
}

#[cfg(test)]
mod tests;
