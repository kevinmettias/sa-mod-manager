//! File reads the doctors need beyond plain text: any encoding, a size cap and
//! executable header flags.

use sa_mod_manager_file_system::sandbox_fs as fs;
use std::path::Path;

const PE_HEADER_OFFSET_FIELD: std::ops::Range<usize> = 0x3C..0x40;
const PE_SIGNATURE: &[u8] = b"PE\0\0";
/// Where the COFF characteristics lie from the start of the PE signature.
const PE_CHARACTERISTICS_FIELD: std::ops::Range<usize> = 22..24;
const PE_LARGE_ADDRESS_AWARE: u16 = 0x0020;
const UTF16_UNIT_BYTES: usize = 2;

fn utf16(bytes: &[u8], unit: fn([u8; UTF16_UNIT_BYTES]) -> u16) -> String
{
    let units: Vec<u16> = bytes
        .chunks_exact(UTF16_UNIT_BYTES)
        .filter_map(|pair| return pair.try_into().ok().map(unit))
        .collect();
    return String::from_utf16_lossy(&units);
}

/// Whether most odd bytes are zero: UTF-16LE text without a byte-order mark.
fn is_unmarked_utf16(bytes: &[u8]) -> bool
{
    let zeros = bytes
        .iter()
        .skip(1)
        .step_by(UTF16_UNIT_BYTES)
        .filter(|byte| return **byte == 0)
        .count();
    return bytes.len() >= 4
        && zeros.saturating_mul(UTF16_UNIT_BYTES) > bytes.len().div_euclid(UTF16_UNIT_BYTES);
}

/// Text in the encoding the bytes show, without control characters. Line
/// breaks are control characters too, so the result is one line.
fn decode_text(bytes: &[u8]) -> String
{
    let text = if let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE])
    {
        utf16(body, u16::from_le_bytes)
    }
    else if let Some(body) = bytes.strip_prefix(&[0xFE, 0xFF])
    {
        utf16(body, u16::from_be_bytes)
    }
    else if is_unmarked_utf16(bytes)
    {
        utf16(bytes, u16::from_le_bytes)
    }
    else if let Ok(text) = std::str::from_utf8(bytes)
    {
        text.to_string()
    }
    else
    {
        bytes.iter().map(|byte| return char::from(*byte)).collect()
    };
    return text
        .trim_start_matches('\u{feff}')
        .chars()
        .filter(|character| return !character.is_control())
        .collect::<String>()
        .trim()
        .to_string();
}

/// A whole file as text, or nothing when it cannot be read.
pub(crate) fn read_text(path: &Path) -> String
{
    return fs::read(path)
        .map(|bytes| return decode_text(&bytes))
        .unwrap_or_default();
}

/// As `read_text`, using at most the first `limit` bytes.
pub(crate) fn read_capped(path: &Path, limit: u64) -> Result<String, String>
{
    let bytes = fs::read(path).map_err(|error| return error.to_string())?;
    let limit = usize::try_from(limit).unwrap_or(bytes.len());
    return Ok(decode_text(bytes.get(..bytes.len().min(limit)).unwrap_or_default()));
}

/// Whether an executable's header carries the 4 GB address-space flag, or
/// `None` when the file is no executable.
pub(crate) fn pe_large_address_aware(path: &Path) -> Option<bool>
{
    let bytes = fs::read(path).ok()?;
    let field: [u8; 4] = bytes.get(PE_HEADER_OFFSET_FIELD)?.try_into().ok()?;
    let header = bytes.get(usize::try_from(u32::from_le_bytes(field)).ok()?..)?;
    if !header.starts_with(PE_SIGNATURE)
    {
        return None;
    }
    let characteristics: [u8; 2] = header.get(PE_CHARACTERISTICS_FIELD)?.try_into().ok()?;
    return Some(u16::from_le_bytes(characteristics) & PE_LARGE_ADDRESS_AWARE != 0);
}
