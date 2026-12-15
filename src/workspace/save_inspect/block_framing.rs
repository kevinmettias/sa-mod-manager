//! Little-endian field reads and the `BLOCK` marker scan that locates each payload.

use super::{U32_BYTES, BLOCK_MARKER_BYTES, BLOCK_MARKER};

pub(super) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32>
{
    let field = bytes.get(offset..)?.first_chunk::<U32_BYTES>()?;
    return Some(u32::from_le_bytes(*field));
}

/// The offset just past each `BLOCK` marker. No proper prefix of the marker is
/// also a suffix of it, so two markers never overlap and every matching window
/// is a marker of its own.
pub(super) fn block_payload_offsets(bytes: &[u8]) -> Vec<usize>
{
    return bytes
        .windows(BLOCK_MARKER_BYTES)
        .enumerate()
        .filter(|(_, window)| *window == BLOCK_MARKER)
        .filter_map(|(index, _)| index.checked_add(BLOCK_MARKER_BYTES))
        .collect();
}
