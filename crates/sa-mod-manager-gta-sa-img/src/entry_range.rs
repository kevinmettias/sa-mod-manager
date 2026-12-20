//! Reading and hashing the bytes of one entry's sector range.

use std::io::{Read, Seek, SeekFrom};
use super::{Path, DirectoryEntry, AppError, fs, COPY_BUFFER_BYTES};

pub(super) fn read_entry_bytes(path: &Path, entry: &DirectoryEntry) -> Result<Vec<u8>, AppError>
{
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(entry.data_offset()))?;
    let mut bytes = vec![0u8; entry.bytes() as usize];
    file.read_exact(&mut bytes)?;
    return Ok(bytes);
}

pub(super) fn hex_lower(bytes: &[u8]) -> String
{
    return bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
}

pub(super) fn entry_range_sha256(path: &Path, entry: &DirectoryEntry) -> Result<String, AppError>
{
    let mut file = fs::File::open(path)?;
    file.seek(SeekFrom::Start(entry.data_offset()))?;
    let mut hasher = sha2::Sha256::new();
    use sha2::Digest;
    let mut remaining = entry.bytes();
    let mut buffer = vec![0u8; COPY_BUFFER_BYTES.min(remaining.max(1) as usize)];
    while remaining > 0
    {
        // Only the last chunk is shorter than the buffer, so shrinking it ends the loop.
        let take = remaining.min(buffer.len() as u64) as usize;
        buffer.truncate(take);
        file.read_exact(&mut buffer)?;
        hasher.update(&buffer);
        remaining = remaining.saturating_sub(take as u64);
    }
    return Ok(format!("sha256:{}", hex_lower(&hasher.finalize())));
}
