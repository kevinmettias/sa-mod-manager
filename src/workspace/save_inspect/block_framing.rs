//! Little-endian field reads and the `BLOCK` marker scan that locates each payload.

use super::{U32_BYTES, BLOCK_MARKER_BYTES, BLOCK_MARKER};

pub(super) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32>
{
    let slice = bytes.get(offset..offset + U32_BYTES)?;
    let array = <[u8; U32_BYTES]>::try_from(slice).ok()?;
    return Some(u32::from_le_bytes(array));
}

pub(super) fn block_payload_offsets(bytes: &[u8]) -> Vec<usize>
{
    let mut offsets = Vec::new();
    let mut index = 0usize;
    while index + BLOCK_MARKER_BYTES <= bytes.len()
    {
        if &bytes[index..index + BLOCK_MARKER_BYTES] == BLOCK_MARKER
        {
            offsets.push(index + BLOCK_MARKER_BYTES);
            index += BLOCK_MARKER_BYTES;
        }
        else
        {
            index += 1;
        }
    }
    return offsets;
}
