//! Inspection and derived editing of GTA San Andreas save files.
//!
//! Format facts (file size 0x31800, `BLOCK`-framed payloads, block 0 header,
//! block 1 script fields, block 15 money, trailing additive checksum) follow the
//! GTAMods format description. The editor only ever writes a *derived* file:
//! opening a save proves the untouched document round-trips byte for byte, the
//! bounded field edits are validated, the checksum is recalculated, and the
//! output is independently re-read before it is reported. The original path is
//! never opened for writing.
use crate::prelude::*;

mod byte_layout;
mod block_framing;
mod checksum;
mod metadata;
mod derived_edit;
mod sample_save;
#[cfg(test)]
mod tests;

use self::byte_layout::{
    SA_SAVE_BYTES, SA_SAVE_MAX_BYTES, SA_CHECKSUM_OFFSET, SA_NAME_BYTES, SA_MONEY_MAX, U32_BYTES,
    BLOCK_MARKER_BYTES, BLOCK_MARKER, BLOCK_1_MARKER, BLOCK_15_INDEX, BLOCK_15_SIZE,
    BLOCK_15_HEADER_BYTES, ON_MISSION_ADDRESS_OFFSET, STATS_BLOCK_INDEX,
    BLOCK_0_BYTES, BLOCK_15_PAYLOAD_BYTES, FIRST_EMPTY_BLOCK_INDEX, SCRIPT_GLOBAL_AREA_BYTES,
    ON_MISSION_ADDRESS_END, EMPTY_BLOCK_PAYLOAD_BYTES,
};
#[cfg(test)]
use self::byte_layout::CANONICAL_BLOCK_COUNT;
use self::block_framing::{u32_at, block_payload_offsets};
use self::checksum::{rewrite_checksum, additive_checksum};
pub use self::metadata::{
    SaSaveInfo, SaveMetadata, inspect_save_file, inspect_save_file_bytes,
    inspect_save_metadata, inspect_save_metadata_bytes,
};
pub use self::derived_edit::{SaSaveDocument, SaSaveEditReport, open_save_document, open_save_document_bytes};
pub use self::sample_save::{sample_save_bytes, sample_save_completed};
