//! Builds a canonical checksum-valid save in memory for tests across the workspace.

use super::{
    SA_SAVE_BYTES, SA_CHECKSUM_OFFSET, U32_BYTES, BLOCK_0_BYTES,
    BLOCK_15_INDEX, BLOCK_15_SIZE, BLOCK_15_HEADER_BYTES, BLOCK_15_PAYLOAD_BYTES,
    FIRST_EMPTY_BLOCK_INDEX, SCRIPT_GLOBAL_AREA_BYTES, ON_MISSION_ADDRESS_OFFSET,
    ON_MISSION_ADDRESS_END, EMPTY_BLOCK_PAYLOAD_BYTES,
};

/// How many points the game counts in all.
const ALL_POINTS: f32 = 187.0;

/// What the made-up save with `points` says of the game's own percentage.
pub fn sample_save_completed(points: u16) -> String
{
    return super::metadata::percent_text(f32::from(points) / ALL_POINTS * 100.0);
}

/// The blocks follow one another from the start of the file, so each is
/// appended in turn; the rest of the file up to the checksum stays zero.
pub fn sample_save_bytes(money: i32, points: u16) -> Vec<u8>
{
    let mut bytes = Vec::with_capacity(SA_SAVE_BYTES);
    let write_block = |bytes: &mut Vec<u8>, payload: &[u8]| {
        bytes.extend_from_slice(b"BLOCK");
        bytes.extend_from_slice(payload);
    };
    // Block 0: version + name.
    let mut header = [0u8; BLOCK_0_BYTES];
    header[..U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
    header[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(b"TEST");
    write_block(&mut bytes, &header);
    // Block 1: no globals, then the script section fields.
    let mut script = [0u8; U32_BYTES + SCRIPT_GLOBAL_AREA_BYTES];
    script[..U32_BYTES].copy_from_slice(&0u32.to_le_bytes());
    script[U32_BYTES + ON_MISSION_ADDRESS_OFFSET..U32_BYTES + ON_MISSION_ADDRESS_END].copy_from_slice(&0u32.to_le_bytes());
    write_block(&mut bytes, &script);
    // Blocks 2..14 get a minimal marker; block 15 carries money.
    for _ in FIRST_EMPTY_BLOCK_INDEX..BLOCK_15_INDEX
    {
        write_block(&mut bytes, &[0u8; EMPTY_BLOCK_PAYLOAD_BYTES]);
    }
    let mut player = [0u8; BLOCK_15_PAYLOAD_BYTES];
    player[..U32_BYTES].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
    player[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(&money.to_le_bytes());
    write_block(&mut bytes, &player);
    // The statistics start with the points made and their total.
    let statistics: Vec<u8> = [f32::from(points), ALL_POINTS].into_iter().flat_map(f32::to_le_bytes).collect();
    write_block(&mut bytes, &statistics);
    bytes.resize(SA_CHECKSUM_OFFSET, 0);
    let sum = bytes
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
    bytes.extend_from_slice(&sum.to_le_bytes());
    return bytes;
}
