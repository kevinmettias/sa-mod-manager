//! Builds a structurally complete canonical save with recognizable values for
//! tests and parity checks.

use super::layout;

const SAMPLE_VERSION: u32 = 0x35DA_1E75;
const SAMPLE_TAG_COUNT: usize = 5;

fn block_bytes(number: usize, payload: Vec<u8>) -> Vec<u8>
{
    let mut bytes = b"BLOCK".to_vec();
    bytes.extend_from_slice(&payload);
    let _ = number;
    return bytes;
}

fn payload_with_len(len: usize) -> Vec<u8>
{
    return vec![0u8; len];
}

fn put_u32(payload: &mut [u8], offset: usize, value: u32)
{
    let Some(slot) = payload.get_mut(offset..offset.saturating_add(4)) else {
        return;
    };
    slot.copy_from_slice(&value.to_le_bytes());
}

fn put_u16(payload: &mut [u8], offset: usize, value: u16)
{
    let Some(slot) = payload.get_mut(offset..offset.saturating_add(2)) else {
        return;
    };
    slot.copy_from_slice(&value.to_le_bytes());
}

fn put_f32(payload: &mut [u8], offset: usize, value: f32)
{
    put_u32(payload, offset, value.to_bits());
}

/// Build a structurally valid save with a few recognizable values.
pub fn sample_save_for_editing() -> Vec<u8>
{
    return sample_save(1);
}

/// The same save with the population of as many zones as the game has gang
/// districts among.
pub fn sample_save_with_districts() -> Vec<u8>
{
    return sample_save(400);
}

fn sample_save(zone_count: u16) -> Vec<u8>
{
    let mut bytes = Vec::new();
    // 0: header
    let mut header = payload_with_len(0x138);
    put_u32(&mut header, 0, SAMPLE_VERSION);
    let name = b"Editor Fixture";
    if let Some(slot) = header.get_mut(4..).and_then(|rest| rest.get_mut(..name.len()))
    {
        slot.copy_from_slice(name);
    }
    put_u16(&mut header, 0xAA, 11);
    put_u32(&mut header, 0xE4, 6);
    bytes.extend(block_bytes(0, header));
    // 1: script (no globals, no threads)
    let mut script = payload_with_len(0x90A);
    put_u32(&mut script, 0, 0);
    put_u32(&mut script, 4 + 0x8F2, 1234);
    put_u32(&mut script, 4 + 0x8FA, 7);
    put_u32(&mut script, 4 + 0x902, 0);
    bytes.extend(block_bytes(1, script));
    // 2: one player, no objects
    let mut players = payload_with_len(4 + 0x224 + 4);
    put_u32(&mut players, 0, 1);
    put_u32(&mut players, 4, 42);
    put_u32(&mut players, 4 + 4, 299);
    put_f32(&mut players, 4 + 0x1C, 150.0);
    put_f32(&mut players, 4 + 0x20, 50.0);
    if let Some(slot) = players.get_mut(4 + 0x1A4) {
        *slot = 2;
    }
    put_u32(&mut players, 4 + 0x1A0, 9);
    bytes.extend(block_bytes(2, players));
    // 3: garages, fixed
    bytes.extend(block_bytes(3, payload_with_len(0x23C7)));
    // 4: no after-death starts
    bytes.extend(block_bytes(4, payload_with_len(0x0B)));
    // 5: no paths
    let mut paths = payload_with_len(4);
    put_u32(&mut paths, 0, 0);
    bytes.extend(block_bytes(5, paths));
    // 6: pickups, fixed: a snapshot, a horseshoe and an oyster still to be
    // taken, a horseshoe that was taken, and another kind with an oyster's model
    let mut pickups = payload_with_len(0x4DD3);
    let records: [(u32, u32, u32); 5] = [(1253, 20, 0), (954, 3, 0), (953, 3, 0), (954, 0, 9), (953, 2, 0)];
    for (record, (model, kind, flags)) in pickups.chunks_exact_mut(0x20).zip(records)
    {
        put_u32(record, 0x18, model);
        put_u32(record, 0x1C, kind | flags << 8);
    }
    bytes.extend(block_bytes(6, pickups));
    // 7: empty
    bytes.extend(block_bytes(7, Vec::new()));
    // 8: no restarts, fixed override
    bytes.extend(block_bytes(8, payload_with_len(2 + 2 + 0x37)));
    // 9: radar blips, fixed
    bytes.extend(block_bytes(9, payload_with_len(0x1B58)));
    // 10: the zone populations, the first with a gang of strength 30
    let mut zones = payload_with_len(usize::from(zone_count).saturating_mul(0x11).saturating_add(10 + 100 + 4));
    put_u32(&mut zones, 4, u32::from(zone_count) << 16);
    put_u32(&mut zones, 10, 30 << 8);
    bytes.extend(block_bytes(10, zones));
    // 11: gangs, fixed
    bytes.extend(block_bytes(11, payload_with_len(0xA0)));
    // 12: no generators, numberplate section
    let mut generators = payload_with_len(6 + 0xF4);
    put_u32(&mut generators, 0, 0);
    bytes.extend(block_bytes(12, generators));
    // 13, 14: empty
    bytes.extend(block_bytes(13, Vec::new()));
    bytes.extend(block_bytes(14, Vec::new()));
    // 15: player info
    let mut info = payload_with_len(0x2C);
    put_u32(&mut info, 0, 0x28);
    put_u32(&mut info, 4, 123_456);
    put_u32(&mut info, 0x10, 100_000);
    bytes.extend(block_bytes(15, info));
    // 16: stats
    let mut stats = payload_with_len(0x794);
    put_f32(&mut stats, 0, 1.5);
    put_u32(&mut stats, 0x148, 77);
    if let Some(slot) = stats.get_mut(0x544..0x549) {
        slot.copy_from_slice(b"MISS1");
    }
    put_u32(&mut stats, 0x584, 3);
    bytes.extend(block_bytes(16, stats));
    // 17: set pieces, fixed
    bytes.extend(block_bytes(17, payload_with_len(0x1A44)));
    // 18: models, fixed
    bytes.extend(block_bytes(18, payload_with_len(0x66CC)));
    // 19: ped relationships, fixed
    bytes.extend(block_bytes(19, payload_with_len(0x280)));
    // 20: tags
    let mut tags = payload_with_len(4 + SAMPLE_TAG_COUNT);
    put_u32(&mut tags, 0, u32::try_from(SAMPLE_TAG_COUNT).unwrap_or_default());
    if let Some(slot) = tags.get_mut(4..4 + SAMPLE_TAG_COUNT)
    {
        slot.copy_from_slice(&[255, 0, 240, 255, 136]);
    }
    bytes.extend(block_bytes(20, tags));
    // 21: IPL flags, fixed
    let mut ipl = payload_with_len(0x103);
    put_u32(&mut ipl, 0, 256);
    bytes.extend(block_bytes(21, ipl));
    // 22: shopping, two changed prices and four flags
    let mut shopping = payload_with_len(4 + 2 * 8 + 4 + 4);
    put_u32(&mut shopping, 0, 2);
    put_u32(&mut shopping, 12, 0xC0DE);
    put_u32(&mut shopping, 16, 750);
    put_u32(&mut shopping, 20, 4);
    put_u32(&mut shopping, 24, 1 << 8);
    bytes.extend(block_bytes(22, shopping));
    // 23: gang wars
    let mut wars = payload_with_len(0x5C);
    put_u32(&mut wars, 0, 0x58);
    put_u32(&mut wars, 8, 2);
    put_u32(&mut wars, 0x24, 1);
    put_u32(&mut wars, 0x28, 2);
    bytes.extend(block_bytes(23, wars));
    // 24: two stunt jumps, first completed
    let mut jumps = payload_with_len(4 + 2 * 0x44);
    put_u32(&mut jumps, 0, 2);
    if let Some(slot) = jumps.get_mut(4 + 0x40) {
        *slot = 1;
    }
    bytes.extend(block_bytes(24, jumps));
    // 25: no ENEX connections
    let mut enex = payload_with_len(4);
    put_u32(&mut enex, 0, 0);
    bytes.extend(block_bytes(25, enex));
    // 26: radio data, fixed
    bytes.extend(block_bytes(26, payload_with_len(0xEFC)));
    // 27: markers, fixed
    bytes.extend(block_bytes(27, payload_with_len(0x8C)));
    // padding + checksum
    bytes.resize(layout::CHECKSUM_OFFSET, 0);
    let checksum = layout::additive_checksum(&bytes);
    bytes.extend_from_slice(&checksum.to_le_bytes());
    return bytes;
}
