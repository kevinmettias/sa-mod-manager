//! Read-only listing of a VER2 directory, bounded by a sample limit and an optional name filter.

use std::io::{Read, Seek, SeekFrom};
use super::{Serialize, Path, AppError, ErrorContext, fs, HEADER_BYTES, U32_BYTES, VER2_MAGIC, u32_le, MAX_ENTRIES, ENTRY_BYTES, u16_le, ENTRY_STREAMING_AT, ENTRY_ARCHIVE_AT, padded_name, ENTRY_NAME_AT, NAME_BYTES, SECTOR_BYTES};

#[derive(Clone, Debug, Serialize)]
pub struct ImgEntry
{
    pub name: String,
    pub offset_sectors: u32,
    pub streaming_sectors: u16,
    pub archive_sectors: u16,
    pub bytes: u64,
    /// The entry's data lies outside the archive file (corrupt directory).
    pub out_of_bounds: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ImgInfo
{
    pub file: String,
    pub file_bytes: u64,
    pub entries: u32,
    pub total_entry_bytes: u64,
    pub out_of_bounds: u32,
    /// Entries matching the filter (all entries when no filter is set).
    pub matched: usize,
    /// The entries returned by the limit/filter, not necessarily all of them.
    pub listed: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    pub sample: Vec<ImgEntry>,
}

/// Inspect a `VER2` IMG. `limit` bounds the returned sample; `filter` matches
/// names case-insensitively.
pub fn inspect_img_archive(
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
    let mut header = [0u8; HEADER_BYTES];
    file.read_exact(&mut header)
        .with_context(|| format!("read IMG header {}", path.display()))?;
    if &header[..U32_BYTES] != VER2_MAGIC
    {
        return Err(AppError::Usage(format!(
            "{} is not a VER2 IMG archive (found {:?}); RPF/other archive formats are not inspected here",
            path.display(),
            String::from_utf8_lossy(&header[..U32_BYTES])
        )));
    }
    let Some(entries) = u32_le(&header, U32_BYTES) else {
        return Err(AppError::Usage(format!("IMG {} has a truncated header", path.display())));
    };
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
    let available = file_bytes.saturating_sub(HEADER_BYTES as u64);
    if directory_bytes > available
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries but the file is too small for its directory",
            path.display()
        )));
    }
    file.seek(SeekFrom::Start(HEADER_BYTES as u64))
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
    let (records, _) = directory.as_chunks::<ENTRY_BYTES>();
    for entry in records
    {
        let (Some(offset_sectors), Some(streaming_sectors), Some(archive_sectors)) = (
            u32_le(entry, 0),
            u16_le(entry, ENTRY_STREAMING_AT),
            u16_le(entry, ENTRY_ARCHIVE_AT),
        ) else {
            return Err(AppError::Usage(format!(
                "IMG {} has a directory entry shorter than its fields",
                path.display()
            )));
        };
        let name = padded_name(&entry[ENTRY_NAME_AT..ENTRY_NAME_AT + NAME_BYTES]);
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
            out_of_bounds = out_of_bounds.saturating_add(1);
        }
        if let Some(filter) = &filter
            && !name.to_ascii_lowercase().contains(filter)
        {
            continue;
        }
        matched = matched.saturating_add(1);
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
