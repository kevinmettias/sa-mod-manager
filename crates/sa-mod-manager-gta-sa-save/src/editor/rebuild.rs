//! Rebuilding a save after a block changes length.
//!
//! Variable-sized blocks cannot be resized in place: every later block moves.
//! The block stream is reassembled with `BLOCK` markers, the game's echo
//! padding is regenerated, and the additive checksum is refreshed.

use crate::prelude::*;

use super::edit::{EditChange, refresh_checksum};
use super::families::{SHOPPING_BLOCK, shopping_size_offset};
use super::layout::{CHECKSUM_OFFSET, MARKER, SAVE_BYTES, SaSaveFile, read_u32};

/// Padding bytes repeat the save this far earlier, as the game writes them.
const PADDING_ECHO: usize = 0xC800;
/// The largest arrays an edit may resize their blocks to.
const MAX_TAGS: u32 = 1000;
const MAX_STUNT_JUMPS: u32 = 1000;
const MAX_AFTER_DEATH_STARTS: u32 = 1000;
const MAX_PATHS: u32 = 1000;
const MAX_CAR_GENERATORS: u32 = 500;
/// The game keeps this many flags of what the player bought, and reads as many
/// into them as the save says.
const MAX_SHOPPING_FLAGS: u32 = 544;
/// Bytes of one stunt-jump record in block 24.
const STUNT_JUMP_STRIDE: usize = 0x44;
/// Bytes of one car-generator record in block 12 and its number-plate trailer.
const CAR_GENERATOR_HEADER: usize = 6;
const CAR_GENERATOR_STRIDE: usize = 0x22;
const CAR_GENERATOR_TRAILER: usize = 0xF4;
/// Bytes of one after-death start in block 4 and one path entry in block 5.
const AFTER_DEATH_HEADER: usize = 0x0B;
const AFTER_DEATH_STRIDE: usize = 0x10;
const PATH_HEADER: usize = 4;
const PATH_STRIDE: usize = 0x1C;

/// Apply a count-changing edit (`tags.count`, `shopping.size`) by resizing
/// the block, rebuilding the file and reparsing it into `save`. Returns `None`
/// when the address is not a structural count.
pub fn structural_edit(
    save: &mut SaSaveFile,
    address: &str,
    value: &str,
) -> Result<Option<EditChange>, AppError>
{
    let simple = match address
    {
        "tags.count" => Some((20usize, 4usize, 1usize, MAX_TAGS)),
        "stunt_jump.count" => Some((24usize, 4usize, STUNT_JUMP_STRIDE, MAX_STUNT_JUMPS)),
        "game_logic.count" =>
        {
            Some((4usize, AFTER_DEATH_HEADER, AFTER_DEATH_STRIDE, MAX_AFTER_DEATH_STARTS))
        }
        "path.count" => Some((5usize, PATH_HEADER, PATH_STRIDE, MAX_PATHS)),
        "car_generator.count" | "shopping.size" => None,
        _ => return Ok(None),
    };
    if address == "car_generator.count"
    {
        return resize_car_generators(save, value).map(Some);
    }
    if address == "shopping.size"
    {
        return resize_shopping_flags(save, value).map(Some);
    }
    let Some((block, header, stride, maximum)) = simple else {
        return Ok(None);
    };
    let old_count = read_u32(save.payload(block), 0).unwrap_or_default();
    let new_count = parse_count(address, value, maximum)?;
    let count = usize::try_from(new_count).map_err(|err| {
        AppError::Usage(format!("{address} does not fit this machine: {err}"))
    })?;
    let body_len = count
        .checked_mul(stride)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let payload_len = header
        .checked_add(body_len)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let old_payload = save.payload(block);
    let mut payload = vec![0u8; payload_len];
    let head_len = header.min(old_payload.len());
    if let (Some(destination), Some(source)) =
        (payload.get_mut(..head_len), old_payload.get(..head_len))
    {
        destination.copy_from_slice(source);
    }
    if let Some(head) = payload.get_mut(..4)
    {
        head.copy_from_slice(&new_count.to_le_bytes());
    }
    let old_body = old_payload.get(header..).unwrap_or_default();
    let copy_len = old_body.len().min(body_len);
    if let (Some(destination), Some(source)) = (
        payload.get_mut(header..header.saturating_add(copy_len)),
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

fn parse_count(address: &str, value: &str, maximum: u32) -> Result<u32, AppError>
{
    let new_count = value.parse::<u32>().map_err(|err| {
        AppError::Usage(format!("{address} needs a non-negative integer: {err}"))
    })?;
    if new_count > maximum
    {
        return Err(AppError::Usage(format!(
            "{address} is {new_count}; the editor allows at most {maximum}"
        )));
    }
    return Ok(new_count);
}

fn resize_car_generators(save: &mut SaSaveFile, value: &str) -> Result<EditChange, AppError>
{
    let address = "car_generator.count";
    let old_payload = save.payload(12);
    let old_count = read_u32(old_payload, 0).unwrap_or_default();
    let new_count = parse_count(address, value, MAX_CAR_GENERATORS)?;
    let old_count_usize = usize::try_from(old_count).unwrap_or_default();
    let new_count_usize = usize::try_from(new_count).map_err(|err| {
        AppError::Usage(format!("{address} does not fit this machine: {err}"))
    })?;
    let old_entries = old_count_usize
        .checked_mul(CAR_GENERATOR_STRIDE)
        .and_then(|len| len.checked_add(CAR_GENERATOR_HEADER))
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let old_trailer = old_payload
        .get(old_entries..old_entries.saturating_add(CAR_GENERATOR_TRAILER))
        .ok_or_else(|| AppError::Usage("block 12 is too short for its number-plate trailer".to_string()))?;
    let new_body = new_count_usize
        .checked_mul(CAR_GENERATOR_STRIDE)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let new_base = CAR_GENERATOR_HEADER
        .checked_add(new_body)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let payload_len = new_base
        .checked_add(CAR_GENERATOR_TRAILER)
        .ok_or_else(|| AppError::Usage(format!("{address} overflows the block size")))?;
    let mut payload = vec![0u8; payload_len];
    let head_len = CAR_GENERATOR_HEADER.min(old_payload.len());
    if let (Some(destination), Some(source)) =
        (payload.get_mut(..head_len), old_payload.get(..head_len))
    {
        destination.copy_from_slice(source);
    }
    if let Some(head) = payload.get_mut(..4)
    {
        head.copy_from_slice(&new_count.to_le_bytes());
    }
    let old_body = old_payload
        .get(CAR_GENERATOR_HEADER..old_entries)
        .unwrap_or_default();
    let copy_len = old_body.len().min(new_body);
    if let (Some(destination), Some(source)) = (
        payload.get_mut(CAR_GENERATOR_HEADER..CAR_GENERATOR_HEADER.saturating_add(copy_len)),
        old_body.get(..copy_len),
    )
    {
        destination.copy_from_slice(source);
    }
    if let Some(destination) = payload.get_mut(new_base..payload_len)
    {
        destination.copy_from_slice(old_trailer);
    }
    let rebuilt = replace_block_payload(save, 12, &payload)?;
    *save = SaSaveFile::parse(rebuilt)?;
    return Ok(EditChange {
        address: address.to_string(),
        old: old_count.to_string(),
        new: new_count.to_string(),
    });
}

/// The flags of what the player bought are the end of their block, after the
/// prices the script changed.
fn resize_shopping_flags(save: &mut SaSaveFile, value: &str) -> Result<EditChange, AppError>
{
    let address = "shopping.size";
    let old_payload = save.payload(SHOPPING_BLOCK);
    let size_at = shopping_size_offset(save);
    let flags_at = size_at.saturating_add(4);
    let old_count = read_u32(old_payload, size_at).unwrap_or_default();
    let new_count = parse_count(address, value, MAX_SHOPPING_FLAGS.max(old_count))?;
    let flags = usize::try_from(new_count).map_err(|err| {
        AppError::Usage(format!("{address} does not fit this machine: {err}"))
    })?;
    let mut payload = old_payload.get(..size_at).unwrap_or_default().to_vec();
    payload.extend_from_slice(&new_count.to_le_bytes());
    payload.extend(old_payload.get(flags_at..).unwrap_or_default().iter().take(flags));
    payload.resize(flags_at.saturating_add(flags), 0);
    let rebuilt = replace_block_payload(save, SHOPPING_BLOCK, &payload)?;
    *save = SaSaveFile::parse(rebuilt)?;
    return Ok(EditChange {
        address: address.to_string(),
        old: old_count.to_string(),
        new: new_count.to_string(),
    });
}

/// Reassemble the save with one block's payload replaced, keeping every other
/// payload and gap byte-identical, then finish the rebuilt layout.
pub fn replace_block_payload(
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
pub fn finish_rebuilt(mut bytes: Vec<u8>) -> Result<Vec<u8>, AppError>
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
