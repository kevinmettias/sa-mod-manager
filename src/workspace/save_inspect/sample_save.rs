//! Builds a canonical checksum-valid save in memory for tests across the workspace.

use super::{
    SA_SAVE_BYTES, SA_CHECKSUM_OFFSET, U32_BYTES, BLOCK_MARKER_BYTES, BLOCK_0_BYTES, BLOCK_1_MARKER,
    BLOCK_15_INDEX, BLOCK_15_SIZE, BLOCK_15_HEADER_BYTES, BLOCK_15_PAYLOAD_BYTES,
    FIRST_EMPTY_BLOCK_INDEX, SCRIPT_GLOBAL_AREA_BYTES, ON_MISSION_ADDRESS_OFFSET,
    ON_MISSION_ADDRESS_END, MISSION_COUNT_OFFSET, MISSION_COUNT_END, EMPTY_BLOCK_PAYLOAD_BYTES,
};

#[cfg(test)]
pub(crate) fn sample_save_bytes(money: i32, missions: u32) -> Vec<u8>
{
    let mut bytes = vec![0u8; SA_SAVE_BYTES];
    let write_block = |bytes: &mut Vec<u8>, offset: usize, payload: &[u8]| {
        bytes[offset..offset + BLOCK_MARKER_BYTES].copy_from_slice(b"BLOCK");
        let start = offset + BLOCK_MARKER_BYTES;
        bytes[start..start + payload.len()].copy_from_slice(payload);
        return start;
    };
    let mut header = vec![0u8; BLOCK_0_BYTES];
    header[..U32_BYTES].copy_from_slice(&1u32.to_le_bytes());
    header[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(b"TEST");
    write_block(&mut bytes, 0, &header);
    let block_1 = BLOCK_1_MARKER;
    let mut script = vec![0u8; U32_BYTES + SCRIPT_GLOBAL_AREA_BYTES];
    script[..U32_BYTES].copy_from_slice(&0u32.to_le_bytes());
    script[U32_BYTES + ON_MISSION_ADDRESS_OFFSET..U32_BYTES + ON_MISSION_ADDRESS_END].copy_from_slice(&0u32.to_le_bytes());
    script[U32_BYTES + MISSION_COUNT_OFFSET..U32_BYTES + MISSION_COUNT_END].copy_from_slice(&missions.to_le_bytes());
    write_block(&mut bytes, block_1, &script);
    let mut offset = block_1 + BLOCK_MARKER_BYTES + script.len();
    for _ in FIRST_EMPTY_BLOCK_INDEX..BLOCK_15_INDEX
    {
        write_block(&mut bytes, offset, &[0u8; EMPTY_BLOCK_PAYLOAD_BYTES]);
        offset += BLOCK_MARKER_BYTES + EMPTY_BLOCK_PAYLOAD_BYTES;
    }
    let mut player = vec![0u8; BLOCK_15_PAYLOAD_BYTES];
    player[..U32_BYTES].copy_from_slice(&BLOCK_15_SIZE.to_le_bytes());
    player[U32_BYTES..BLOCK_15_HEADER_BYTES].copy_from_slice(&money.to_le_bytes());
    write_block(&mut bytes, offset, &player);
    let sum = bytes[..SA_CHECKSUM_OFFSET]
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
    bytes[SA_CHECKSUM_OFFSET..].copy_from_slice(&sum.to_le_bytes());
    return bytes;
}
