//! Reads a Windows executable's PE header to judge whether it is large-address-aware.

use super::{Path, fs};

/// The PE fields this module reads to judge large-address-awareness.
pub(super) const DOS_HEADER_BYTES: usize = 0x40;

pub(super) const PE_OFFSET_AT: usize = 0x3C;

pub(super) const PE_SIGNATURE_BYTES: usize = 4;

pub(super) const PE_HEADER_MIN_BYTES: usize = 24;

pub(super) const COFF_CHARACTERISTICS_AT: usize = 18;

pub(super) const COFF_CHARACTERISTICS_END: usize = 20;

pub(super) const CHARACTERISTICS_LARGE_ADDRESS_AWARE: u16 = 0x0020;

pub(crate) fn pe_large_address_aware(path: &Path) -> Option<bool>
{
    let bytes = fs::read(path).ok()?;
    if bytes.len() < DOS_HEADER_BYTES
    {
        return None;
    }
    let lfanew = u32::from_le_bytes(bytes[PE_OFFSET_AT..DOS_HEADER_BYTES].try_into().ok()?) as usize;
    if lfanew.saturating_add(PE_HEADER_MIN_BYTES) > bytes.len()
    {
        return None;
    }
    if &bytes[lfanew..lfanew + PE_SIGNATURE_BYTES] != b"PE\0\0"
    {
        return None;
    }
    let characteristics = u16::from_le_bytes(
        bytes[lfanew + PE_SIGNATURE_BYTES + COFF_CHARACTERISTICS_AT..lfanew + PE_SIGNATURE_BYTES + COFF_CHARACTERISTICS_END].try_into().ok()?,
    );
    return Some(characteristics & CHARACTERISTICS_LARGE_ADDRESS_AWARE != 0);
}
