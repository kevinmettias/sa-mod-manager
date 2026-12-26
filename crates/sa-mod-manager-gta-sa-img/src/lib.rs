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

mod error;
mod layout;
mod listing;
mod directory;
mod entry_range;
mod verification;
pub mod edit_plan;
pub mod plan;
#[cfg(not(target_arch = "wasm32"))]
mod derived_output;
#[cfg(not(target_arch = "wasm32"))]
mod replacement;
#[cfg(not(target_arch = "wasm32"))]
mod removal;
#[cfg(not(target_arch = "wasm32"))]
mod extraction;

pub use self::error::{ImgContext, ImgError};
#[cfg(not(target_arch = "wasm32"))]
pub use self::extraction::{ImgEntryReport, extract_img_entry};
pub use self::listing::{ImgEntry, ImgInfo, inspect_img_archive};
#[cfg(not(target_arch = "wasm32"))]
pub use self::removal::{ImgRemoveReport, remove_img_entry};
#[cfg(not(target_arch = "wasm32"))]
pub use self::replacement::{ImgTransformReport, replace_img_entry};
pub use self::verification::{ImgVerification, verify_img_archive};

use self::layout::{
    COPY_BUFFER_BYTES, ENTRY_ARCHIVE_AT, ENTRY_BYTES, ENTRY_NAME_AT, ENTRY_STREAMING_AT,
    HEADER_BYTES, MAX_ENTRIES, NAME_BYTES, SECTOR_BYTES, U32_BYTES, VER2_MAGIC, padded_name,
    u16_le, u32_le,
};
use self::directory::{DirectoryEntry, find_entry, read_directory, read_directory_lenient};
#[cfg(not(target_arch = "wasm32"))]
use self::derived_output::{copy_range, new_output_path, temporary_sibling};
use self::entry_range::{entry_range_sha256, read_entry_bytes};
use crate::error::{ImgContext as ErrorContext, ImgError as AppError};

mod prelude
{
    pub(crate) use std::ffi::OsStr;
    pub(crate) use sa_mod_manager_file_system::sandbox_fs as fs;
    pub(crate) use std::path::{Path, PathBuf};
    pub(crate) use serde::Serialize;
}

use crate::prelude::*;
use sa_mod_manager_content_identity::sha256_bytes;
use std::time::{SystemTime, UNIX_EPOCH};

/// Read and frame one save file from disk.
pub(crate) fn sha256_file(path: &Path) -> Result<String, AppError>
{
    return sa_mod_manager_content_identity::sha256_file(path)
        .with_context(|| format!("hash {}", path.display()));
}

pub(crate) fn unix_now() -> u64
{
    return SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
}

pub(crate) fn absolute_path(path: PathBuf) -> PathBuf
{
    if path.is_absolute() || path.as_os_str().is_empty()
    {
        return path;
    }
    return std::path::absolute(&path).unwrap_or(path);
}

#[cfg(test)]
mod tests;
