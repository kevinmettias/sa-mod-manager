//! VER2 header and directory-entry byte layout, and little-endian decoding of its fields.


pub(super) const SECTOR_BYTES: u64 = 2048;

/// A `u16` or `u32` directory field is two or four little-endian bytes.
pub(super) const U16_BYTES: usize = 2;

pub(super) const U32_BYTES: usize = 4;

/// The header is the magic and the entry count.
pub(super) const HEADER_BYTES: usize = 2 * U32_BYTES;

/// Field offsets inside one 32-byte directory entry.
pub(super) const ENTRY_STREAMING_AT: usize = U32_BYTES;

pub(super) const ENTRY_ARCHIVE_AT: usize = U32_BYTES + U16_BYTES;

pub(super) const ENTRY_NAME_AT: usize = 2 * U32_BYTES;

pub(super) const VER2_MAGIC: &[u8; 4] = b"VER2";

pub(super) const ENTRY_BYTES: usize = 32;

pub(super) const NAME_BYTES: usize = 24;

/// Bound the directory read so a corrupt count cannot allocate unbounded memory.
pub(super) const MAX_ENTRIES: u32 = 1_000_000;

pub(super) const COPY_BUFFER_BYTES: usize = 1024 * 1024;

/// `None` when the field runs past the end of `bytes`.
pub(super) fn u16_le(bytes: &[u8], offset: usize) -> Option<u16>
{
    let field = bytes.get(offset..)?.first_chunk::<U16_BYTES>()?;
    return Some(u16::from_le_bytes(*field));
}

/// `None` when the field runs past the end of `bytes`.
pub(super) fn u32_le(bytes: &[u8], offset: usize) -> Option<u32>
{
    let field = bytes.get(offset..)?.first_chunk::<U32_BYTES>()?;
    return Some(u32::from_le_bytes(*field));
}

/// The zero bytes between the end of the header and `entry_table_bytes` of
/// directory entries and the first data sector; `None` when the directory
/// reaches past that sector.
pub(super) fn directory_padding(data_start_sectors: u64, entry_table_bytes: usize) -> Option<u64>
{
    let data_start = data_start_sectors.checked_mul(SECTOR_BYTES)?;
    let header_written = (HEADER_BYTES as u64).checked_add(entry_table_bytes as u64)?;
    return data_start.checked_sub(header_written);
}

pub(super) fn padded_name(raw: &[u8]) -> String
{
    let name = raw.split(|byte| *byte == 0).next().unwrap_or(raw);
    return String::from_utf8_lossy(name).trim().to_string();
}
