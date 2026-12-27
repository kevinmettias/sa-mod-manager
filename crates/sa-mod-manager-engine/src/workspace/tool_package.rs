//! The packages a modding tool applies by itself, such as those of an archive editor: what one would
//! write into the game, and a new one from a mod of the library. The package with the tool's
//! `tool-package.toml` knows the format; the manager reads, writes and checks the files.

use crate::capabilities::package_store::{ToolPackageSpec, tool_package_specs};
use crate::prelude::*;

mod content_selection;
mod export_folder;
mod package_export;
#[cfg(test)]
mod tests;

use self::content_selection::is_packaged_content;
use self::export_folder::ensure_replaceable_export_folder;
pub use self::package_export::{ToolPackageExportRequest, export_tool_package};
#[cfg(test)]
use self::package_export::{ToolPackageBuildRequest, build_tool_package};

/// One file a tool's package writes into a game archive.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ToolPackageTarget
{
    pub archive: String,
    pub destination: String,
    pub source: String,
}

/// What a tool's package declares it would write.
#[derive(Clone, Debug, Serialize)]
pub struct ToolPackageSummary
{
    pub package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub targets: Vec<ToolPackageTarget>,
}

/// What a module says about a manifest.
#[derive(Deserialize)]
struct ManifestAnswer
{
    name: Option<String>,
    version: Option<String>,
    author: Option<String>,
    targets: Vec<ToolPackageTarget>,
}

/// Manifests are small; a megabyte is generous and bounds a hostile archive.
const MANIFEST_MAX_BYTES: usize = 1024 * 1024;

/// Human- and key-stable label for one install target: `archive::destination` when the package
/// writes inside an archive, or the bare destination when it writes a loose game file.
pub fn tool_package_target_label(archive: &str, destination: &str) -> String
{
    if archive.is_empty()
    {
        return destination.to_string();
    }
    return format!("{archive}::{destination}");
}

/// Read the manifest of a tool's package (zip, 7z or folder) and list the archives and destinations
/// it would write, so a step by hand can say what it changes without the tool installed.
pub fn inspect_tool_package(path: &Path) -> Result<ToolPackageSummary, AppError>
{
    let formats = tool_package_specs();
    for format in &formats
    {
        if let Some(manifest) = read_package_text_file(path, &format.manifest, MANIFEST_MAX_BYTES)?
        {
            return read_manifest(format, path, &manifest);
        }
    }
    if formats.is_empty()
    {
        return Err(AppError::Usage(
            "no loaded package reads the packages of a modding tool".to_string(),
        ));
    }
    let missing: Vec<String> = formats
        .iter()
        .map(|format| return format!("no {}; not an {} package", format.manifest, format.tool))
        .collect();
    return Err(AppError::Usage(format!("{} has {}", path.display(), missing.join(", and "))));
}

fn read_manifest(format: &ToolPackageSpec, path: &Path, manifest: &str) -> Result<ToolPackageSummary, AppError>
{
    let answer = ask(format, path, &serde_json::json!({ "action": "read", "manifest": manifest }))?;
    let answer: ManifestAnswer = serde_json::from_value(answer).map_err(|err| {
        return AppError::Tool(format!("plugin `{}` answered `read` wrongly: {err}", format.plugin.id));
    })?;
    return Ok(ToolPackageSummary {
        package: path.display().to_string(),
        name: answer.name,
        version: answer.version,
        author: answer.author,
        targets: answer.targets,
    });
}

/// Ask the module that knows `format` about the package at `path`.
fn ask(format: &ToolPackageSpec, path: &Path, request: &serde_json::Value) -> Result<serde_json::Value, AppError>
{
    let answer = crate::adapter_codecs::CodecSet::invoke_plugin(
        &format.plugin,
        path,
        crate::capabilities::PluginOperation::ToolPackage.id(),
        request,
    )?;
    if let Some(error) = answer.get("error").and_then(serde_json::Value::as_str)
    {
        return Err(AppError::Usage(error.to_string()));
    }
    return Ok(answer);
}
