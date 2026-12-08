//! Read-only inspection of GTA SA IMG archives (`VER2`).
//!
//! The archive begins with the ASCII magic `VER2`, an entry count, then one
//! 32-byte directory entry per file: sector offset, streaming sectors, archive
//! sectors and a 24-byte name. Data is addressed in 2048-byte sectors. Nothing
//! here writes: editing archives stays a manual OpenIV/IMG-tool step.

use crate::prelude::*;
use std::io::{Read, Seek, SeekFrom};

const SECTOR_BYTES: u64 = 2048;
const VER2_MAGIC: &[u8; 4] = b"VER2";
const ENTRY_BYTES: usize = 32;
const NAME_BYTES: usize = 24;
/// Bound the directory read so a corrupt count cannot allocate unbounded memory.
const MAX_ENTRIES: u32 = 1_000_000;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgEntry
{
    pub(crate) name: String,
    pub(crate) offset_sectors: u32,
    pub(crate) streaming_sectors: u16,
    pub(crate) archive_sectors: u16,
    pub(crate) bytes: u64,
    /// The entry's data lies outside the archive file (corrupt directory).
    pub(crate) out_of_bounds: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ImgInfo
{
    pub(crate) file: String,
    pub(crate) file_bytes: u64,
    pub(crate) entries: u32,
    pub(crate) total_entry_bytes: u64,
    pub(crate) out_of_bounds: u32,
    /// Entries matching the filter (all entries when no filter is set).
    pub(crate) matched: usize,
    /// The entries returned by the limit/filter, not necessarily all of them.
    pub(crate) listed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) filter: Option<String>,
    pub(crate) sample: Vec<ImgEntry>,
}

fn padded_name(raw: &[u8]) -> String
{
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    return String::from_utf8_lossy(&raw[..end]).trim().to_string();
}

/// Inspect a `VER2` IMG. `limit` bounds the returned sample; `filter` matches
/// names case-insensitively.
pub(crate) fn inspect_img_archive(
    path: &Path,
    limit: usize,
    filter: Option<&str>,
) -> Result<ImgInfo, AppError>
{
    let mut file = fs::File::open(path)
        .with_context(|| format!("open IMG {}", path.display()))?;
    let file_bytes = file
        .metadata()
        .with_context(|| format!("metadata {}", path.display()))?
        .len();
    let mut header = [0u8; 8];
    file.read_exact(&mut header)
        .with_context(|| format!("read IMG header {}", path.display()))?;
    if &header[..4] != VER2_MAGIC
    {
        return Err(AppError::Usage(format!(
            "{} is not a VER2 IMG archive (found {:?}); RPF/other archive formats are not inspected here",
            path.display(),
            String::from_utf8_lossy(&header[..4])
        )));
    }
    let entries = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    if entries > MAX_ENTRIES
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries, above the safety cap",
            path.display()
        )));
    }
    let directory_bytes = u64::from(entries)
        .checked_mul(ENTRY_BYTES as u64)
        .ok_or_else(|| AppError::Usage("IMG directory size overflow".to_string()))?;
    let available = file_bytes.saturating_sub(8);
    if directory_bytes > available
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries but the file is too small for its directory",
            path.display()
        )));
    }
    file.seek(SeekFrom::Start(8))
        .with_context(|| format!("seek IMG directory {}", path.display()))?;
    let mut directory = vec![0u8; directory_bytes as usize];
    file.read_exact(&mut directory)
        .with_context(|| format!("read IMG directory {}", path.display()))?;

    let filter = filter
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    let mut sample = Vec::new();
    let mut matched = 0usize;
    let mut total_entry_bytes = 0u64;
    let mut out_of_bounds = 0u32;
    for index in 0..entries as usize
    {
        let start = index * ENTRY_BYTES;
        let entry = &directory[start..start + ENTRY_BYTES];
        let offset_sectors = u32::from_le_bytes([entry[0], entry[1], entry[2], entry[3]]);
        let streaming_sectors = u16::from_le_bytes([entry[4], entry[5]]);
        let archive_sectors = u16::from_le_bytes([entry[6], entry[7]]);
        let name = padded_name(&entry[8..8 + NAME_BYTES]);
        let sectors = if archive_sectors == 0
        {
            u64::from(streaming_sectors)
        }
        else
        {
            u64::from(archive_sectors)
        };
        let bytes = sectors.saturating_mul(SECTOR_BYTES);
        total_entry_bytes = total_entry_bytes.saturating_add(bytes);
        let data_end = u64::from(offset_sectors)
            .saturating_mul(SECTOR_BYTES)
            .saturating_add(bytes);
        let entry_out_of_bounds = data_end > file_bytes;
        if entry_out_of_bounds
        {
            out_of_bounds += 1;
        }
        if let Some(filter) = &filter
            && !name.to_ascii_lowercase().contains(filter)
        {
            continue;
        }
        matched += 1;
        if sample.len() >= limit
        {
            continue;
        }
        sample.push(ImgEntry {
            name,
            offset_sectors,
            streaming_sectors,
            archive_sectors,
            bytes,
            out_of_bounds: entry_out_of_bounds,
        });
    }
    let listed = sample.len();
    return Ok(ImgInfo {
        file: path.display().to_string(),
        file_bytes,
        entries,
        total_entry_bytes,
        out_of_bounds,
        matched,
        listed,
        filter,
        sample,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn sample_img() -> Vec<u8>
    {
        let entries = 2u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(VER2_MAGIC);
        bytes.extend_from_slice(&entries.to_le_bytes());
        let mut entry = |offset: u32, sectors: u16, name: &str| {
            bytes.extend_from_slice(&offset.to_le_bytes());
            bytes.extend_from_slice(&sectors.to_le_bytes());
            bytes.extend_from_slice(&0u16.to_le_bytes());
            let mut raw = [0u8; NAME_BYTES];
            raw[..name.len()].copy_from_slice(name.as_bytes());
            bytes.extend_from_slice(&raw);
        };
        entry(1, 1, "alpha.dff");
        entry(2, 2, "beta.txd");
        bytes.resize(4 * SECTOR_BYTES as usize, 0);
        return bytes;
    }

    #[test]
    fn lists_entries_and_filters_names()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-img-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("fixture");
        let path = root.join("gta3.img");
        fs::write(&path, sample_img()).expect("write img");
        let info = inspect_img_archive(&path, 10, None).expect("inspect");
        assert_eq!(info.entries, 2);
        assert_eq!(info.sample.len(), 2);
        assert_eq!(info.sample[0].name, "alpha.dff");
        assert_eq!(info.sample[0].bytes, SECTOR_BYTES);
        assert_eq!(info.sample[1].bytes, 2 * SECTOR_BYTES);
        assert_eq!(info.out_of_bounds, 0);

        let filtered = inspect_img_archive(&path, 10, Some("BETA")).expect("filter");
        assert_eq!(filtered.sample.len(), 1);
        assert_eq!(filtered.sample[0].name, "beta.txd");
        assert_eq!(filtered.matched, 1);
        assert_eq!(filtered.filter.as_deref(), Some("beta"));

        let limited = inspect_img_archive(&path, 1, None).expect("limit");
        assert_eq!(limited.sample.len(), 1);
        assert_eq!(limited.listed, 1);
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
