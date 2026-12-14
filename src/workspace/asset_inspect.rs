//! Inspection and derived transformations of GTA SA IMG archives (`VER2`).
//!
//! The archive begins with the ASCII magic `VER2`, an entry count, then one
//! 32-byte directory entry per file: sector offset, streaming sectors, archive
//! sectors and a 24-byte name. Data is addressed in 2048-byte sectors.
//!
//! Transformations write a *derived* archive and never the source: entries are
//! re-addressed into a freshly laid-out data area, untouched data is copied
//! verbatim, the replacement payload is padded to whole sectors, and the result
//! is reopened and checked (directory, bounds, target bytes) before it is
//! reported.
use crate::prelude::*;

mod layout;
mod listing;
mod directory;
mod derived_output;
mod entry_range;
mod replacement;
mod removal;
mod extraction;
mod verification;

use self::layout::{
    COPY_BUFFER_BYTES, ENTRY_ARCHIVE_AT, ENTRY_BYTES, ENTRY_NAME_AT, ENTRY_STREAMING_AT,
    HEADER_BYTES, MAX_ENTRIES, NAME_BYTES, SECTOR_BYTES, U32_BYTES, VER2_MAGIC, padded_name,
    u16_le, u32_le,
};
pub(crate) use self::listing::inspect_img_archive;
use self::directory::{DirectoryEntry, find_entry, read_directory, read_directory_lenient};
use self::derived_output::{copy_range, new_output_path, temporary_sibling};
use self::entry_range::{entry_range_sha256, read_entry_bytes};
pub(crate) use self::replacement::replace_img_entry;
pub(crate) use self::removal::remove_img_entry;
pub(crate) use self::extraction::extract_img_entry;
pub(crate) use self::verification::verify_img_archive;

#[cfg(test)]
mod tests;
