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
        archives.push(describe_archive(&path, directory));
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

#[cfg(test)]
mod tests
{
    use super::*;
    use std::io::Write;

    fn fixture_root(name: &str) -> std::path::PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-foreign-{name}-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        return root;
    }

    fn write_zip(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).expect("create fixture");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).expect("write fixture");
            zip.write_all(text.as_bytes()).expect("write fixture");
        }
        zip.finish().expect("finish fixture");
    }

    #[test]
    fn foreign_archives_report_their_declared_metadata()
    {
        let directory = fixture_root("scan");
        write_zip(
            &directory.join("pink-sherry.zip"),
            &[
                ("PinkSherry/modinfo.ini", "name=Pink Sherry\nversion=v1.0\n"),
                ("PinkSherry/natives/x64/test.tex", "texture"),
            ],
        );
        write_zip(
            &directory.join("plain.zip"),
            &[("Plain/file.txt", "hello")],
        );
        fs::write(directory.join("notes.txt"), b"not an archive").expect("write fixture");

        let archives = scan_foreign_archives(&directory).expect("scan");
        assert_eq!(archives.len(), 2, "only archives are listed");
        let flavored = archives
            .iter()
            .find(|archive| archive.path.ends_with("pink-sherry.zip"))
            .expect("flavored archive listed");
        let metadata = flavored
            .metadata
            .iter()
            .find(|metadata| metadata.format == "fluffy-modinfo")
            .expect("modinfo is reported");
        assert_eq!(metadata.name.as_deref(), Some("Pink Sherry"));
        assert_eq!(metadata.version.as_deref(), Some("v1.0"));
        let plain = archives
            .iter()
            .find(|archive| archive.path.ends_with("plain.zip"))
            .expect("plain archive listed");
        assert!(plain.metadata.is_empty());
        assert_eq!(plain.entries, 1);
        fs::remove_dir_all(&directory).expect("remove fixture");
    }
}
