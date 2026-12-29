//! Reading a GTA San Andreas save into typed blocks.
//!
//! [`layout`] walks the documented PC block table and verifies every marker;
//! [`views`] projects the blocks a save editor exposes as typed values. The
//! eventual editor writes through this module so a derived or in-place edit
//! keeps the untouched bytes, the padding and the additive checksum intact.

pub mod address;
pub mod copy;
pub mod edit;
pub mod families;
mod fixture;
mod garage_vehicles;
pub mod garages;
pub mod layout;
pub mod presets;
pub mod rebuild;
pub mod schema;
pub mod views;
pub mod world;

use crate::prelude::*;
use std::path::Path;

pub use address::{FieldEntry, FieldKind, ResolvedField, enumerate, list_fields, resolve};
pub use copy::{CopyReport, copy_state};
pub use edit::{EditChange, EditReport, edit_save};
pub use fixture::{sample_save_for_editing, sample_save_with_districts};
pub use layout::{SaSaveFile, SaveBlock};
pub use presets::{PRESETS, PresetInfo, preset_edits, preset_list};
pub use views::SaSaveDump;

/// Read and frame one save file from disk.
pub fn read_save(path: &Path) -> Result<SaSaveFile, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    return SaSaveFile::parse(bytes);
}

/// Read a save and produce the typed dump used by the CLI and UI.
pub fn dump_save(path: &Path) -> Result<SaSaveDump, AppError>
{
    let save = read_save(path)?;
    return Ok(SaSaveDump::read(&save));
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod edit_tests;

#[cfg(test)]
mod reproduce_tests;
