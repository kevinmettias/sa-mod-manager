//! Parsed directory entries: reading the directory with or without bounds enforcement and finding one entry by name.

use std::io::{Read, Seek, SeekFrom};
use super::{Path, AppError, ENTRY_BYTES, SECTOR_BYTES, ErrorContext, fs, HEADER_BYTES, U32_BYTES, VER2_MAGIC, u32_le, MAX_ENTRIES, u16_le, ENTRY_STREAMING_AT, ENTRY_ARCHIVE_AT, padded_name, ENTRY_NAME_AT, NAME_BYTES};

pub(super) fn read_directory(path: &Path) -> Result<(u64, Vec<DirectoryEntry>), AppError>
{
    return read_directory_inner(path, BoundsCheck::Enforced);
}

/// Read the directory without refusing an out-of-bounds entry, so `asset
/// verify` can report every structural problem instead of stopping at the first.
pub(super) fn read_directory_lenient(path: &Path) -> Result<(u64, Vec<DirectoryEntry>), AppError>
{
    return read_directory_inner(path, BoundsCheck::Lenient);
}

#[derive(Clone, Debug)]
pub(super) struct DirectoryEntry
{
    pub(super) raw: [u8; ENTRY_BYTES],
    pub(super) name: String,
    pub(super) offset_sectors: u32,
    pub(super) streaming_sectors: u16,
    pub(super) archive_sectors: u16,
}

impl DirectoryEntry
{
    pub(super) fn bytes(&self) -> u64
    {
        return self.sectors().saturating_mul(SECTOR_BYTES);
    }

    pub(super) fn sectors(&self) -> u64
    {
        return if self.archive_sectors == 0
        {
            u64::from(self.streaming_sectors)
        }
        else
        {
            u64::from(self.archive_sectors)
        };
    }

    pub(super) fn data_offset(&self) -> u64
    {
        return u64::from(self.offset_sectors).saturating_mul(SECTOR_BYTES);
    }
}

/// Whether an out-of-bounds directory entry is an error or is reported as-is.
#[derive(Clone, Copy)]
pub(super) enum BoundsCheck
{
    Enforced,
    Lenient,
}

impl BoundsCheck
{
    pub(super) fn is_enforced(self) -> bool
    {
        return matches!(self, BoundsCheck::Enforced);
    }
}

pub(super) fn find_entry<'a>(
    entries: &'a [DirectoryEntry],
    name: &str,
) -> Result<Option<&'a DirectoryEntry>, AppError>
{
    let wanted = name.to_ascii_lowercase();
    let matches = entries
        .iter()
        .filter(|entry| entry.name.to_ascii_lowercase() == wanted)
        .collect::<Vec<_>>();
    return match matches.as_slice()
    {
        [] => Ok(None),
        [entry] => Ok(Some(*entry)),
        _ =>
        {
            Err(AppError::Usage(format!(
                "IMG directory contains more than one entry named `{name}`; refusing an ambiguous transform"
            )))
        }
    };
}

pub(super) fn read_directory_inner(
    path: &Path,
    bounds: BoundsCheck,
) -> Result<(u64, Vec<DirectoryEntry>), AppError>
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
            "{} is not a VER2 IMG archive; only VER2 directories can be transformed here",
            path.display()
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
    if directory_bytes > file_bytes.saturating_sub(HEADER_BYTES as u64)
    {
        return Err(AppError::Usage(format!(
            "IMG {} declares {entries} entries but the file is too small for its directory",
            path.display()
        )));
    }
    file.seek(SeekFrom::Start(HEADER_BYTES as u64))?;
    let mut directory = vec![0u8; directory_bytes as usize];
    file.read_exact(&mut directory)
        .with_context(|| format!("read IMG directory {}", path.display()))?;
    let mut parsed = Vec::with_capacity(entries as usize);
    let (records, _) = directory.as_chunks::<ENTRY_BYTES>();
    for &raw in records
    {
        let (Some(offset_sectors), Some(streaming_sectors), Some(archive_sectors)) = (
            u32_le(&raw, 0),
            u16_le(&raw, ENTRY_STREAMING_AT),
            u16_le(&raw, ENTRY_ARCHIVE_AT),
        ) else {
            return Err(AppError::Usage(format!(
                "IMG {} has a directory entry shorter than its fields",
                path.display()
            )));
        };
        let entry = DirectoryEntry {
            name: padded_name(&raw[ENTRY_NAME_AT..ENTRY_NAME_AT + NAME_BYTES]),
            offset_sectors,
            streaming_sectors,
            archive_sectors,
            raw,
        };
        let end = entry
            .data_offset()
            .saturating_add(entry.bytes());
        if bounds.is_enforced() && end > file_bytes
        {
            return Err(AppError::Usage(format!(
                "IMG {} entry `{}` points outside the archive ({} > {file_bytes}); refusing to transform a corrupt directory",
                path.display(),
                entry.name,
                end
            )));
        }
        parsed.push(entry);
    }
    return Ok((file_bytes, parsed));
}
