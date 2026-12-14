//! Byte offsets, sizes and markers of the GTA SA save format that inspection and editing rely on.

pub(super) const SA_SAVE_BYTES: usize = 0x31800;

/// A file up to four times the canonical size is judged (and rejected) rather
/// than read as a different format.
pub(super) const SA_SAVE_MAX_BYTES: usize = 4 * SA_SAVE_BYTES;

pub(super) const SA_CHECKSUM_OFFSET: usize = 0x317FC;

pub(super) const SA_NAME_BYTES: usize = 100;

pub(super) const SA_MONEY_MAX: i64 = 999_999_999;

/// A little-endian `u32` field is four bytes.
pub(super) const U32_BYTES: usize = 4;

/// Every payload is framed by the five-byte `BLOCK` marker.
pub(super) const BLOCK_MARKER_BYTES: usize = 5;

pub(super) const BLOCK_MARKER: &[u8; BLOCK_MARKER_BYTES] = b"BLOCK";

pub(super) const BLOCK_0_BYTES: usize = 0x138;

pub(super) const BLOCK_1_MARKER: usize = BLOCK_MARKER_BYTES + BLOCK_0_BYTES;

/// The player-info block (money) is block 15 in the documented framing.
pub(super) const BLOCK_15_INDEX: usize = 15;

pub(super) const BLOCK_15_SIZE: u32 = 0x28;

/// Block 15's payload opens with its size dword and then the money value.
pub(super) const BLOCK_15_HEADER_BYTES: usize = 2 * U32_BYTES;

#[cfg(test)]
pub(super) const BLOCK_15_PAYLOAD_BYTES: usize = 0x2C;

/// Blocks between the header block (0) and the player-info block (15).
#[cfg(test)]
pub(super) const FIRST_EMPTY_BLOCK_INDEX: usize = 2;

/// Script section offsets the format documents for the two editable fields.
#[cfg(test)]
pub(super) const SCRIPT_GLOBAL_AREA_BYTES: usize = 0x0900;

pub(super) const ON_MISSION_ADDRESS_OFFSET: usize = 0x0578;

#[cfg(test)]
pub(super) const ON_MISSION_ADDRESS_END: usize = ON_MISSION_ADDRESS_OFFSET + U32_BYTES;

pub(super) const MISSION_COUNT_OFFSET: usize = 0x08FA;

#[cfg(test)]
pub(super) const MISSION_COUNT_END: usize = MISSION_COUNT_OFFSET + U32_BYTES;

/// Blocks 2..14 carry an empty eight-byte payload in the canonical framing.
#[cfg(test)]
pub(super) const EMPTY_BLOCK_PAYLOAD_BYTES: usize = 8;

/// Fixed marker count a canonical save carries (header, script, 13 empties,
/// player info).
#[cfg(test)]
pub(super) const CANONICAL_BLOCK_COUNT: usize = 16;
