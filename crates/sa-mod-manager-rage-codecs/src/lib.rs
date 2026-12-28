//! RAGE engine codecs for GTA IV: IMG v3 archives, RSC5 texture dictionaries,
//! compiled scripts, the stitched pause map and marker positions.
//!
//! Every reader works through [`FileSource`], so the host file system and the
//! sandboxed guest share one implementation. The format facts are recorded in
//! `docs/formats/gta-iv-save.md`.

pub mod archive_cipher;
pub mod gta_iv;
pub mod image_archive;
pub mod resource;
pub mod script;
mod source;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::indexing_slicing)]
mod test_files;
#[cfg(test)]
mod tests;
pub mod texture_dictionary;
mod texture_pixels;

use std::fmt;

pub use source::{FileSource, HostFileSource};

/// A decoded RGBA picture with straight alpha. A map is opaque.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A RAGE codec failure with a user-readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodecError(String);

impl CodecError
{
    pub(crate) fn new(message: impl Into<String>) -> Self
    {
        return Self(message.into());
    }

    pub(crate) fn within(&self, context: &str) -> Self
    {
        return Self(format!("{context}: {}", self.0));
    }
}

impl fmt::Display for CodecError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.0);
    }
}

impl std::error::Error for CodecError {}

impl From<String> for CodecError
{
    fn from(message: String) -> Self
    {
        return Self(message);
    }
}

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let end = offset.checked_add(2)?;
    let array: [u8; 2] = bytes.get(offset..end)?.try_into().ok()?;
    return Some(u16::from_le_bytes(array));
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let array: [u8; 4] = bytes.get(offset..end)?.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

/// The text of a NUL-terminated string at the start of `bytes`.
pub(crate) fn text_until_nul(bytes: &[u8]) -> String
{
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    return String::from_utf8_lossy(bytes.get(..end).unwrap_or(&[])).into_owned();
}

pub(crate) fn to_usize(value: u32) -> Result<usize, CodecError>
{
    return usize::try_from(value)
        .map_err(|_| CodecError::new(format!("{value} does not fit this platform")));
}
