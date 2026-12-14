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

pub(super) fn u16_le(bytes: &[u8], offset: usize) -> u16
{
    let mut array = [0u8; U16_BYTES];
    array.copy_from_slice(&bytes[offset..offset + U16_BYTES]);
    return u16::from_le_bytes(array);
}

pub(super) fn u32_le(bytes: &[u8], offset: usize) -> u32
{
    let mut array = [0u8; U32_BYTES];
    array.copy_from_slice(&bytes[offset..offset + U32_BYTES]);
    return u32::from_le_bytes(array);
}

pub(super) fn padded_name(raw: &[u8]) -> String
{
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    return String::from_utf8_lossy(&raw[..end]).trim().to_string();
}
