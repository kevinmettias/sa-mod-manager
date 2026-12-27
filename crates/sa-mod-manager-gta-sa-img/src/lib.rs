//! Reading GTA SA IMG archives (`VER2`) and planning changed copies of them.
//!
//! The archive begins with the ASCII magic `VER2`, an entry count, then one
//! 32-byte directory entry per file: sector offset, streaming sectors, archive
//! sectors and a 24-byte name. Data is addressed in 2048-byte sectors.
//!
//! A changed copy is planned and never written here: entries are re-addressed
//! into a freshly laid-out data area, data that stays is named where it lies in
//! the old archive, and a new file is padded to whole sectors. The program
//! writes the copy and compares it with the original.

mod error;
mod layout;
mod listing;
mod directory;
mod verification;
pub mod edit_plan;

pub use self::error::{ImgContext, ImgError};
pub use self::listing::{ImgEntry, ImgInfo, inspect_img_archive};
pub use self::verification::{ImgVerification, verify_img_archive};

use self::layout::{
    ENTRY_ARCHIVE_AT, ENTRY_BYTES, ENTRY_NAME_AT, ENTRY_STREAMING_AT,
    HEADER_BYTES, MAX_ENTRIES, NAME_BYTES, SECTOR_BYTES, U32_BYTES, VER2_MAGIC, padded_name,
    u16_le, u32_le,
};
use self::directory::read_directory_lenient;
use crate::error::{ImgContext as ErrorContext, ImgError as AppError};

mod prelude
{
    pub(crate) use sa_mod_manager_file_system::sandbox_fs as fs;
    pub(crate) use std::path::Path;
    pub(crate) use serde::Serialize;
}

use crate::prelude::*;

#[cfg(test)]
mod tests;
