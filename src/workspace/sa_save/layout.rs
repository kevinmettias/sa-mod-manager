//! Framing for a GTA San Andreas save file.
//!
//! A save is exactly [`SAVE_BYTES`] bytes: the blocks documented for the PC
//! save sit one after another, each preceded by the five-byte `BLOCK` marker,
//! followed by padding and the additive checksum. Block payload lengths are
//! mostly fixed or derived from a count inside the block, so the walk below
//! never guesses a marker: it computes the payload length, then verifies the
//! marker at the resulting position. A few blocks carry undocumented padding
//! between the computed end and the next marker; those gaps are preserved and
//! reported rather than silently dropped.

use crate::prelude::*;

/// Canonical size of a PC GTA San Andreas save.
pub(crate) const SAVE_BYTES: usize = 0x31800;
/// The checksum covers every byte before its own four-byte field.
pub(crate) const CHECKSUM_OFFSET: usize = 0x317FC;
/// Every block is introduced by this five-byte marker.
pub(crate) const MARKER: &[u8; 5] = b"BLOCK";
/// The block table has 28 entries, numbered 0 through 27.
pub(crate) const BLOCK_COUNT: usize = 28;
/// A computed end may differ from the real marker by this many padded bytes.
const MARKER_SEARCH: usize = 64;

/// One block's name in the documented PC save layout.
pub(crate) const BLOCK_NAMES: [&str; BLOCK_COUNT] = [
    "simple vars",
    "script",
    "players and objects",
    "garages",
    "game logic",
    "paths",
    "pickups",
    "phone info",
    "restart locations",
    "radar blips",
    "zones",
    "gangs",
    "car generators",
    "ped generators",
    "audio script object",
    "player info",
    "stats",
    "set pieces",
    "models",
    "ped relationships",
    "tags",
    "IPL flags",
    "shopping",
    "gang wars",
    "stunt jumps",
    "ENEX connections",
    "radio data",
    "3D markers",
];

/// One located block inside a save file.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveBlock
{
    /// Documented block number (0..=27).
    pub(crate) number: usize,
    /// Documented name.
    pub(crate) name: &'static str,
    /// Offset of the payload (the byte after `BLOCK`).
    pub(crate) payload_offset: usize,
    /// Payload length in bytes.
    pub(crate) length: usize,
    /// Bytes between the computed payload end and the next marker, if any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) gap_after: Vec<u8>,
}

/// A parsed save file: original bytes plus the located block table.
#[derive(Debug)]
pub(crate) struct SaSaveFile
{
    pub(crate) bytes: Vec<u8>,
    pub(crate) blocks: Vec<SaveBlock>,
    pub(crate) padding_start: usize,
    pub(crate) notes: Vec<String>,
}

impl SaSaveFile
{
    /// Parse a save from its bytes, verifying size, markers and checksum.
    pub(crate) fn parse(bytes: Vec<u8>) -> Result<Self, AppError>
    {
        if bytes.len() != SAVE_BYTES
        {
            return Err(AppError::Usage(format!(
                "a GTA SA save is {SAVE_BYTES} bytes; this file is {} bytes",
                bytes.len()
            )));
        }
        let mut notes = Vec::new();
        let mut blocks = Vec::with_capacity(BLOCK_COUNT);
        let mut position = 0usize;
        for number in 0..BLOCK_COUNT
        {
            let marker = bytes
                .get(position..position.saturating_add(MARKER.len()))
                .unwrap_or_default();
            if marker != MARKER
            {
                return Err(AppError::Usage(format!(
                    "block {number} ({}) is not at offset {position:#x}; the save is not a supported PC save",
                    BLOCK_NAMES.get(number).copied().unwrap_or("?")
                )));
            }
            let payload_offset = position.saturating_add(MARKER.len());
            let computed = payload_length(number, &bytes, payload_offset)?;
            let mut length = computed;
            let mut gap = Vec::new();
            let expected = payload_offset.saturating_add(computed);
            if number.saturating_add(1) < BLOCK_COUNT && !has_marker(&bytes, expected)
            {
                match find_marker_near(&bytes, expected)
                {
                    Some(marker_offset) if marker_offset >= payload_offset =>
                    {
                        length = marker_offset.saturating_sub(payload_offset);
                        gap = bytes
                            .get(expected..marker_offset)
                            .unwrap_or_default()
                            .to_vec();
                        notes.push(format!(
                            "block {number} ({}) ends at {marker_offset:#x}, {} byte(s) past the documented length",
                            BLOCK_NAMES.get(number).copied().unwrap_or("?"),
                            gap.len()
                        ));
                    }
                    _ =>
                    {
                        return Err(AppError::Usage(format!(
                            "block {number} ({}) has no following marker near {expected:#x}",
                            BLOCK_NAMES.get(number).copied().unwrap_or("?")
                        )));
                    }
                }
            }
            let payload = bytes
                .get(payload_offset..payload_offset.saturating_add(length))
                .unwrap_or_default();
            if payload.len() != length
            {
                return Err(AppError::Usage(format!(
                    "block {number} ({}) runs past the end of the save",
                    BLOCK_NAMES.get(number).copied().unwrap_or("?")
                )));
            }
            blocks.push(SaveBlock {
                number,
                name: BLOCK_NAMES.get(number).copied().unwrap_or("?"),
                payload_offset,
                length,
                gap_after: gap,
            });
            position = payload_offset.saturating_add(length).saturating_add(gap_len(&blocks));
        }
        let padding_start = position;
        if padding_start > CHECKSUM_OFFSET
        {
            return Err(AppError::Usage(format!(
                "the block table ends at {padding_start:#x}, past the checksum at {CHECKSUM_OFFSET:#x}"
            )));
        }
        let checksum = additive_checksum(&bytes);
        let stored = read_u32(&bytes, CHECKSUM_OFFSET).unwrap_or(u32::MAX);
        if checksum != stored
        {
            notes.push(format!(
                "additive checksum is {checksum:#010x}, the file stores {stored:#010x}; the save is edited or not a PC save"
            ));
        }
        else
        {
            notes.push("additive checksum matches".to_string());
        }
        return Ok(Self {
            bytes,
            blocks,
            padding_start,
            notes,
        });
    }

    /// The payload bytes of one block, or an empty slice when absent.
    pub(crate) fn payload(&self, number: usize) -> &[u8]
    {
        let Some(block) = self.blocks.get(number) else {
            return &[];
        };
        return self
            .bytes
            .get(block.payload_offset..block.payload_offset.saturating_add(block.length))
            .unwrap_or_default();
    }

    /// The stored checksum field.
    pub(crate) fn stored_checksum(&self) -> u32
    {
        return read_u32(&self.bytes, CHECKSUM_OFFSET).unwrap_or_default();
    }

    /// Whether the additive checksum matches.
    pub(crate) fn checksum_ok(&self) -> bool
    {
        return additive_checksum(&self.bytes) == self.stored_checksum();
    }
}

/// The trailing gap of the block just pushed, for the position math above.
fn gap_len(blocks: &[SaveBlock]) -> usize
{
    return blocks.last().map(|block| block.gap_after.len()).unwrap_or_default();
}

fn has_marker(bytes: &[u8], offset: usize) -> bool
{
    return bytes
        .get(offset..offset.saturating_add(MARKER.len()))
        .map(|window| window == MARKER)
        .unwrap_or(false);
}

/// Find the nearest `BLOCK` marker within [`MARKER_SEARCH`] bytes of `expected`.
fn find_marker_near(bytes: &[u8], expected: usize) -> Option<usize>
{
    let start = expected.saturating_sub(MARKER_SEARCH);
    let end = expected
        .saturating_add(MARKER_SEARCH)
        .saturating_add(MARKER.len())
        .min(bytes.len());
    let window = bytes.get(start..end)?;
    for (index, _) in window.windows(MARKER.len()).enumerate()
    {
        let offset = start.saturating_add(index);
        if has_marker(bytes, offset)
        {
            return Some(offset);
        }
    }
    return None;
}

/// Additive checksum over every byte before the checksum field.
pub(crate) fn additive_checksum(bytes: &[u8]) -> u32
{
    let covered = bytes.get(..CHECKSUM_OFFSET).unwrap_or(bytes);
    return covered
        .iter()
        .fold(0u32, |sum, byte| sum.wrapping_add(u32::from(*byte)));
}

/// Read a little-endian `u32` without panicking on a short buffer.
pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let window = bytes.get(offset..offset.saturating_add(4))?;
    let array: [u8; 4] = window.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

/// Read a little-endian `u16` without panicking on a short buffer.
pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let window = bytes.get(offset..offset.saturating_add(2))?;
    let array: [u8; 2] = window.try_into().ok()?;
    return Some(u16::from_le_bytes(array));
}

/// Read a little-endian `f32` without panicking on a short buffer.
pub(crate) fn read_f32(bytes: &[u8], offset: usize) -> Option<f32>
{
    return read_u32(bytes, offset).map(f32::from_bits);
}

fn count_u32(bytes: &[u8], offset: usize) -> Result<usize, AppError>
{
    let value = read_u32(bytes, offset).ok_or_else(|| {
        AppError::Usage(format!("block data is too short to read a count at {offset:#x}"))
    })?;
    return usize::try_from(value).map_err(|err| {
        AppError::Usage(format!("block count {value} does not fit this machine: {err}"))
    });
}

/// Checked addition for block-length arithmetic.
fn add(left: usize, right: usize) -> Result<usize, AppError>
{
    return left
        .checked_add(right)
        .ok_or_else(|| AppError::Usage("save block length overflows".to_string()));
}

/// Checked multiplication for block-length arithmetic.
fn mul(value: usize, factor: usize) -> Result<usize, AppError>
{
    return value
        .checked_mul(factor)
        .ok_or_else(|| AppError::Usage("save block length overflows".to_string()));
}

/// Compute one block's payload length from its documented layout.
fn payload_length(
    number: usize,
    bytes: &[u8],
    payload: usize,
) -> Result<usize, AppError>
{
    return match number
    {
        0 => Ok(0x138),
        1 =>
        {
            let globals = count_u32(bytes, payload)?;
            let section = add(add(payload, 4)?, globals)?;
            let threads = count_u32(bytes, add(section, 0x902)?)?;
            let threads_bytes = mul(threads, 0x106)?;
            return add(add(add(4, globals)?, 0x906)?, threads_bytes);
        }
        2 =>
        {
            let players = count_u32(bytes, payload)?;
            let players_bytes = mul(players, 0x224)?;
            let objects_offset = add(add(payload, 4)?, players_bytes)?;
            let objects = count_u32(bytes, objects_offset)?;
            let objects_bytes = mul(objects, 0x3C)?;
            return add(add(add(4, players_bytes)?, 4)?, objects_bytes);
        }
        3 => Ok(0x23C7),
        4 =>
        {
            let starts = count_u32(bytes, payload)?;
            return add(0x0B, mul(starts, 0x10)?);
        }
        5 =>
        {
            let paths = count_u32(bytes, payload)?;
            return add(4, mul(paths, 0x1C)?);
        }
        6 => Ok(0x4DD3),
        7 | 13 | 14 => Ok(0),
        8 =>
        {
            let wasted = usize::from(read_u16(bytes, payload).unwrap_or_default());
            let wasted_bytes = mul(wasted, 0x14)?;
            let busted_offset = add(add(payload, 2)?, wasted_bytes)?;
            let busted = usize::from(read_u16(bytes, busted_offset).unwrap_or_default());
            let busted_bytes = mul(busted, 0x14)?;
            return add(add(add(add(2, wasted_bytes)?, 2)?, busted_bytes)?, 0x37);
        }
        9 => Ok(0x1B58),
        10 =>
        {
            let info = usize::from(read_u16(bytes, add(payload, 4)?).unwrap_or_default());
            let pop = usize::from(read_u16(bytes, add(payload, 6)?).unwrap_or_default());
            let map = usize::from(read_u16(bytes, add(payload, 8)?).unwrap_or_default());
            let info_bytes = mul(info, 0x20)?;
            let pop_bytes = mul(pop, 0x11)?;
            let map_bytes = mul(map, 0x20)?;
            return add(
                add(add(add(add(10, info_bytes)?, pop_bytes)?, map_bytes)?, 100)?,
                4,
            );
        }
        11 => Ok(0xA0),
        12 =>
        {
            let generators = count_u32(bytes, payload)?;
            return add(add(6, mul(generators, 0x22)?)?, 0xF4);
        }
        15 => Ok(0x2C),
        16 => Ok(0x794),
        17 => Ok(0x1A44),
        18 => Ok(0x66CC),
        19 => Ok(0x280),
        20 =>
        {
            let tags = count_u32(bytes, payload)?;
            return add(4, tags);
        }
        21 => Ok(0x103),
        22 =>
        {
            let count = count_u32(bytes, payload)?;
            let size = count_u32(bytes, add(payload, 4)?)?;
            if count == 0
            {
                return add(8, size);
            }
            return add(4, mul(count, 8)?);
        }
        23 => Ok(0x5C),
        24 =>
        {
            let jumps = count_u32(bytes, payload)?;
            return add(4, mul(jumps, 0x44)?);
        }
        25 =>
        {
            // The ENEX path length is not stored as a count; the block ends at
            // the next marker.
            let start = add(payload, 4)?;
            let rest = bytes.get(start..).unwrap_or_default();
            let Some(index) = rest
                .windows(MARKER.len())
                .position(|window| window == MARKER)
            else {
                return Err(AppError::Usage(
                    "the ENEX block has no following marker".to_string(),
                ));
            };
            return add(4, index);
        }
        26 => Ok(0xEFC),
        27 => Ok(0x8C),
        other => Err(AppError::Usage(format!("unknown save block {other}"))),
    };
}
