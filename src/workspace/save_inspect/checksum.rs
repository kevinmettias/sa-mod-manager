//! The trailing additive checksum: computing it and rewriting it into a save.

use super::{SA_CHECKSUM_OFFSET, U32_BYTES};

/// Store the checksum in its trailing field. A buffer too short to hold the
/// field is left as it is; callers check the save's size first.
pub(super) fn rewrite_checksum(bytes: &mut [u8])
{
    let sum = additive_checksum(bytes);
    let field = bytes
        .get_mut(SA_CHECKSUM_OFFSET..)
        .and_then(|tail| tail.first_chunk_mut::<U32_BYTES>());
    if let Some(field) = field
    {
        *field = sum.to_le_bytes();
    }
}

/// The sum of every byte before the checksum field. The format defines it as
/// a 32-bit sum that wraps.
pub(super) fn additive_checksum(bytes: &[u8]) -> u32
{
    return bytes
        .iter()
        .take(SA_CHECKSUM_OFFSET)
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
}
