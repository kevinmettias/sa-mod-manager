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
    let lfanew_bytes = bytes.get(PE_OFFSET_AT..DOS_HEADER_BYTES)?;
    let lfanew = u32::from_le_bytes(lfanew_bytes.try_into().ok()?) as usize;
    let pe_header = bytes.get(lfanew..)?;
    if pe_header.len() < PE_HEADER_MIN_BYTES
    {
        return None;
    }
    let (signature, coff_header) = pe_header.split_at_checked(PE_SIGNATURE_BYTES)?;
    if signature != b"PE\0\0"
    {
        return None;
    }
    let characteristics_bytes = coff_header.get(COFF_CHARACTERISTICS_AT..COFF_CHARACTERISTICS_END)?;
    let characteristics = u16::from_le_bytes(characteristics_bytes.try_into().ok()?);
    return Some(characteristics & CHARACTERISTICS_LARGE_ADDRESS_AWARE != 0);
}
