//! Reading a GTA San Andreas save into typed blocks.
//!
//! [`layout`] walks the documented PC block table and verifies every marker;
//! [`views`] projects the blocks a save editor exposes as typed values. The
//! eventual editor writes through this module so a derived or in-place edit
//! keeps the untouched bytes, the padding and the additive checksum intact.

pub(crate) mod address;
pub(crate) mod copy;
pub(crate) mod edit;
pub(crate) mod families;
pub(crate) mod garages;
pub(crate) mod layout;
pub(crate) mod presets;
pub(crate) mod rebuild;
pub(crate) mod schema;
pub(crate) mod views;
pub(crate) mod world;

use crate::prelude::*;
use std::path::Path;

pub(crate) use address::{FieldEntry, FieldKind, enumerate, resolve};
pub(crate) use copy::copy_state;
pub(crate) use edit::edit_save;
pub(crate) use presets::{preset_edits, preset_list};
pub(crate) use layout::SaSaveFile;
pub(crate) use views::SaSaveDump;

/// Read and frame one save file from disk.
pub(crate) fn read_save(path: &Path) -> Result<SaSaveFile, AppError>
{
    let bytes = fs::read(path)
        .with_context(|| format!("read save file {}", path.display()))?;
    return SaSaveFile::parse(bytes);
}

/// Read a save and produce the typed dump used by the CLI and UI.
pub(crate) fn dump_save(path: &Path) -> Result<SaSaveDump, AppError>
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

#[cfg(test)]
mod layout_parity;
