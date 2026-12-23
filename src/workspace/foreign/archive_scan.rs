//! Read-only description of the mod archives in a foreign manager's folder: shape and declared package metadata.

use crate::prelude::{AppError, PackageMetadata, analyze_package};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// One archive found in a foreign manager's mod folder, described without
/// importing or extracting it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignArchive
{
    pub(crate) path: String,
    pub(crate) entries: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<String>,
    pub(crate) metadata: Vec<PackageMetadata>,
    /// Why the archive could not be read, when it could not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

// extension-vocabulary: allow: generic archive containers scanned as foreign package sources
const FOREIGN_ARCHIVE_EXTENSIONS: [&str; 4] = ["zip", "rar", "7z", "wrap"];

/// Describe every mod archive in `directory` (Fluffy Manager's
/// `Games/<GAME>/Mods`, a Mod Organizer downloads folder, or any archive set).
/// Read-only: an entry reports its shape and declared package metadata
/// (`modinfo.ini`, manifests) so a later import can be chosen deliberately.
pub(crate) fn scan_foreign_archives(directory: &Path) -> Result<Vec<ForeignArchive>, AppError>
{
    let entries = fs::read_dir(directory)?;
    let mut archives = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_file() || !is_foreign_archive(&path)
        {
            continue;
        }
        let describe_archive_value = describe_archive(&path, directory);
        archives.push(describe_archive_value);
    }
    archives.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(archives);
}

fn is_foreign_archive(path: &Path) -> bool
{
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    return FOREIGN_ARCHIVE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str());
}

fn describe_archive(path: &Path, directory: &Path) -> ForeignArchive
{
    let path_text = path.display().to_string();
    return match analyze_package(path, directory)
    {
        Ok(report) => ForeignArchive {
            path: path_text,
            entries: report.entries.len(),
            shape: report.shape.map(|shape| shape.as_str().to_string()),
            metadata: report.package_metadata,
            error: None,
        },
        Err(err) => ForeignArchive {
            path: path_text,
            entries: 0,
            shape: None,
            metadata: Vec::new(),
            error: Some(err.to_string()),
        },
    };
}
