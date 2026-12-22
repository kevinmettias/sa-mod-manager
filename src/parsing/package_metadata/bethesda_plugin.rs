//! Bethesda TES4 plugin header reader: master files become `after` declarations and HEDR supplies the version.

use super::{log_warn, Path, PackageMetadata, read_package_bytes_file, DeclaredDependency};

/// A TES4 plugin opens with its magic, data size and flags before records.
pub(super) const U32_BYTES: usize = 4;

pub(super) const TES4_MAGIC_BYTES: usize = 4;

pub(super) const TES4_HEADER_BYTES: usize = 24;

pub(super) const TES4_DATA_SIZE_AT: usize = 4;

pub(super) const TES4_FLAGS_AT: usize = 8;

pub(super) const TES4_COMPRESSED_FLAG: u32 = 0x0004_0000;

pub(super) const TES4_RECORD_HEADER_BYTES: usize = 6;

pub(super) const TES4_FIELD_SIZE_AT: usize = 4;

pub(super) const MAX_PLUGIN_HEADER_BYTES: usize = 1024 * 1024;

/// Presentation metadata parsed from one Bethesda plugin file.
pub(super) fn bethesda_plugin_metadata(package: &Path, path: &str) -> Option<PackageMetadata>
{
    return match read_package_bytes_file(package, path, MAX_PLUGIN_HEADER_BYTES)
    {
        Ok(Some(bytes)) => parse_bethesda_plugin(&bytes, path),
        Ok(None) => None,
        Err(err) =>
        {
            log_warn!("could not read plugin {path}: {err}");
            None
        }
    };
}

/// Bethesda plugin headers declare their master files. A master must load
/// before the plugin that needs it, so each master becomes an `after`
/// declaration (this plugin loads after that file).
pub(super) fn parse_bethesda_plugin(bytes: &[u8], source: &str) -> Option<PackageMetadata>
{
    let header = bytes.get(..TES4_HEADER_BYTES)?;
    if header.get(..TES4_MAGIC_BYTES)? != b"TES4"
    {
        return None;
    }
    let data_size = u32::from_le_bytes(*header.get(TES4_DATA_SIZE_AT..)?.first_chunk::<U32_BYTES>()?) as usize;
    let flags = u32::from_le_bytes(*header.get(TES4_FLAGS_AT..)?.first_chunk::<U32_BYTES>()?);
    // Compressed header data (rare) is not decoded here; report nothing rather
    // than guessing at the master list.
    if flags & TES4_COMPRESSED_FLAG != 0
    {
        return None;
    }
    let mut offset = TES4_HEADER_BYTES;
    let end = TES4_HEADER_BYTES
        .saturating_add(data_size)
        .min(bytes.len());
    let mut masters = Vec::new();
    let mut version = None;
    while let Some(start) = offset
        .checked_add(TES4_RECORD_HEADER_BYTES)
        .filter(|start| *start <= end)
    {
        let record_header = bytes.get(offset..start)?;
        let kind = record_header.get(..U32_BYTES)?;
        let size = usize::from(u16::from_le_bytes(
            record_header
                .get(TES4_FIELD_SIZE_AT..)?
                .try_into()
                .ok()?,
        ));
        let Some(data) = bytes.get(start..start.saturating_add(size)) else {
            break;
        };
        if kind == b"MAST"
        {
            let name = String::from_utf8_lossy(data)
                .trim_matches('\0')
                .trim()
                .to_string();
            if !name.is_empty()
            {
                masters.push(name);
            }
        }
        else if kind == b"HEDR" && let Some(field) = data.first_chunk::<U32_BYTES>()
        {
            let value = f32::from_le_bytes(*field);
            version = Some(format!("{value}"));
        }
        offset = start.saturating_add(size);
    }
    let file_name = source.rsplit('/').next().unwrap_or(source);
    let id = file_name
        .rsplit_once('.')
        .map(|(stem, _)| stem.to_string())
        .unwrap_or_else(|| file_name.to_string());
    let dependencies = masters
        .into_iter()
        .map(|master| DeclaredDependency {
            id: master,
            version: None,
            kind: crate::model::DeclaredDependencyKind::After,
            mandatory: true,
        })
        .collect::<Vec<_>>();
    if dependencies.is_empty() && version.is_none()
    {
        return None;
    }
    return Some(PackageMetadata {
        source: source.to_string(),
        format: crate::model::MetadataFormat::Bethesda,
        id: Some(id),
        name: Some(file_name.to_string()),
        version,
        description: None,
        author: None,
        dependencies,
        screenshot: None,
    });
}
