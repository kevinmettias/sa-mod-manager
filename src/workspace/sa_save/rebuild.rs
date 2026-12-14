//! Rebuilding a save after a block changes length.
//!
//! Variable-sized blocks cannot be resized in place: every later block moves.
//! The block stream is reassembled with `BLOCK` markers, the game's echo
//! padding is regenerated, and the additive checksum is refreshed.

use crate::prelude::*;

use super::edit::{EditChange, refresh_checksum};
use super::layout::{CHECKSUM_OFFSET, MARKER, SAVE_BYTES, SaSaveFile, read_u32};

/// Padding bytes repeat the save this far earlier, as the game writes them.
const PADDING_ECHO: usize = 0xC800;
/// The largest gang-tag array an edit may resize the block to.
const MAX_TAGS: u32 = 1000;
/// The largest stunt-jump array an edit may resize the block to.
const MAX_STUNT_JUMPS: u32 = 1000;
/// Bytes of one stunt-jump record in block 24.
const STUNT_JUMP_STRIDE: usize = 0x44;

/// Apply a count-changing edit (`tags.count`, `stunt_jump.count`) by resizing
/// the block, rebuilding the file and reparsing it into `save`. Returns `None`
/// when the address is not a structural count.
pub(crate) fn structural_edit(
    save: &mut SaSaveFile,
    address: &str,
    value: &str,
) -> Result<Option<EditChange>, AppError>
{
    let (block, stride, maximum) = match address
    {
        "tags.count" => (20usize, 1usize, MAX_TAGS),
        "stunt_jump.count" => (24usize, STUNT_JUMP_STRIDE, MAX_STUNT_JUMPS),
        _ => return Ok(None),
    };
    let old_count = read_u32(save.payload(block), 0).unwrap_or_default();
    let new_count = value.parse::<u32>().map_err(|err| {
        AppError::Usage(format!("{address} needs a non-negative integer: {err}"))
    })?;
    if new_count > maximum
    {
        return Err(AppError::Usage(format!(
            "{address} is {new_count}; the editor allows at most {maximum}"
        )));
    }
    let count = usize::try_from(new_count).map_err(|err| {
        AppError::Usage(format!("{address} does not fit this machine: {err}"))
    })?;
    let body_len = count
        .checked_mul(stride)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let payload_len = body_len
        .checked_add(4)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let mut payload = vec![0u8; payload_len];
    if let Some(head) = payload.get_mut(..4)
    {
        head.copy_from_slice(&new_count.to_le_bytes());
    }
    let old_body = save.payload(block).get(4..).unwrap_or_default();
    let copy_len = old_body.len().min(body_len);
    if let (Some(destination), Some(source)) = (
        payload.get_mut(4..4usize.saturating_add(copy_len)),
        old_body.get(..copy_len),
    )
    {
        destination.copy_from_slice(source);
    }
    let rebuilt = replace_block_payload(save, block, &payload)?;
    *save = SaSaveFile::parse(rebuilt)?;
    return Ok(Some(EditChange {
        address: address.to_string(),
        old: old_count.to_string(),
        new: new_count.to_string(),
    }));
}

/// Reassemble the save with one block's payload replaced, keeping every other
/// payload and gap byte-identical, then finish the rebuilt layout.
pub(crate) fn replace_block_payload(
    save: &SaSaveFile,
    block: usize,
    payload: &[u8],
) -> Result<Vec<u8>, AppError>
{
    let mut bytes: Vec<u8> = Vec::with_capacity(SAVE_BYTES);
    for number in 0..save.blocks.len()
    {
        let Some(entry) = save.blocks.get(number) else {
            return Err(AppError::Usage(format!("the save has no block {number}")));
        };
        let data = if number == block
        {
            payload
        }
        else
        {
            save.payload(number)
        };
        bytes.extend_from_slice(MARKER);
        bytes.extend_from_slice(data);
        bytes.extend_from_slice(&entry.gap_after);
    }
    return finish_rebuilt(bytes);
}

/// Pad a block stream to the checksum offset with the echo padding rule and
/// refresh the checksum.
pub(crate) fn finish_rebuilt(mut bytes: Vec<u8>) -> Result<Vec<u8>, AppError>
{
    if bytes.len() > CHECKSUM_OFFSET
    {
        return Err(AppError::Usage(format!(
            "the rebuilt blocks end at {:#x}, past the checksum at {CHECKSUM_OFFSET:#x}",
            bytes.len()
        )));
    }
    let padding_start = bytes.len();
    bytes.resize(CHECKSUM_OFFSET.saturating_add(4), 0);
    for offset in padding_start..CHECKSUM_OFFSET
    {
        let echoed = offset
            .checked_sub(PADDING_ECHO)
            .and_then(|origin| bytes.get(origin).copied())
            .unwrap_or(0);
        if let Some(slot) = bytes.get_mut(offset)
        {
            *slot = echoed;
        }
    }
    refresh_checksum(&mut bytes)?;
    return Ok(bytes);
}
