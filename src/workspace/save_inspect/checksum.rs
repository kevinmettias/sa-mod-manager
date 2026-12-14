//! The trailing additive checksum: computing it and rewriting it into a save.

use super::{SA_CHECKSUM_OFFSET, U32_BYTES};

pub(super) fn rewrite_checksum(bytes: &mut [u8])
{
    let sum = additive_checksum(bytes);
    bytes[SA_CHECKSUM_OFFSET..SA_CHECKSUM_OFFSET + U32_BYTES].copy_from_slice(&sum.to_le_bytes());
}

pub(super) fn additive_checksum(bytes: &[u8]) -> u32
{
    return bytes[..SA_CHECKSUM_OFFSET]
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
}
