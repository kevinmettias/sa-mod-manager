use crate::prelude::*;

mod markup;
mod xml_entities;
mod assembly_reading;
mod package_export;
mod export_folder;
mod content_selection;
mod scaffold_writing;
#[cfg(test)]
mod tests;

use self::markup::{OivNode, OivTag, oiv_nodes, oiv_attribute};
use self::xml_entities::{xml_escape, xml_unescape};
use self::assembly_reading::parse_oiv_assembly;
pub(crate) use self::package_export::{export_oiv, OivExportRequest};
#[cfg(test)]
pub(crate) use self::package_export::{OivBuildRequest, build_oiv_package};
use self::export_folder::ensure_replaceable_export_folder;
use self::content_selection::is_oiv_file_content;
use self::scaffold_writing::{write_assembly, write_oiv_readme, write_oiv_plan};

/// One file an OpenIV package writes into a game archive.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct OivInstallTarget
{
    pub(crate) archive: String,
    pub(crate) destination: String,
    pub(crate) source: String,
}

/// What an `.oiv` package declares it would write, read from its
/// `assembly.xml`: metadata plus one target per `<add>` element.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct OivPackageSummary
{
    pub(crate) package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    pub(crate) targets: Vec<OivInstallTarget>,
}

const OIV_ASSEMBLY_ENTRY: &str = "assembly.xml";
/// Assembly manifests are small; a megabyte is generous and bounds a hostile
/// archive.
const OIV_ASSEMBLY_MAX_BYTES: usize = 1024 * 1024;

/// Human- and key-stable label for one OIV install target: `archive::destination`
/// when the package writes inside an archive, or the bare destination when it
/// writes a loose game file (OpenIV supports both).
pub(crate) fn oiv_target_label(archive: &str, destination: &str) -> String
{
    if archive.is_empty()
    {
        return destination.to_string();
    }
    return format!("{archive}::{destination}");
}

/// Read an OpenIV package's manifest (zip, 7z or folder) and list the archives
/// and destinations it would write, so a manual OpenIV step can say what it
/// actually changes without OpenIV installed.
pub(crate) fn inspect_oiv_package(path: &Path) -> Result<OivPackageSummary, AppError>
{
    let text = read_package_text_file(path, OIV_ASSEMBLY_ENTRY, OIV_ASSEMBLY_MAX_BYTES)?
        .ok_or_else(|| {
            AppError::Usage(format!(
                "{} has no {OIV_ASSEMBLY_ENTRY}; not an OpenIV package",
                path.display()
            ))
        })?;
    let assembly = parse_oiv_assembly(&text);
    return Ok(OivPackageSummary {
        package: path.display().to_string(),
        name: assembly.name,
        version: assembly.version,
        author: assembly.author,
        targets: assembly.targets,
    });
}
