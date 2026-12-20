//! GTA San Andreas codecs: radar tiles from `models/gta3.img` and collectible
//! positions read from the install's files.

mod positions;
mod radar;

use std::fmt;
use std::path::Path;

/// A decoded RGBA image a codec produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A GTA SA codec failure with a user-readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError
{
    Usage(String),
}

impl fmt::Display for CodecError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            CodecError::Usage(message) => formatter.write_str(message),
        };
    }
}

impl std::error::Error for CodecError {}

/// Adds a descriptive context prefix to an underlying error, matching the
/// host's error-context convention.
pub trait CodecContext<Output>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, CodecError>
    where
        F: FnOnce() -> S,
        S: fmt::Display;
}

impl<Output, Failure: fmt::Display> CodecContext<Output> for Result<Output, Failure>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, CodecError>
    where
        F: FnOnce() -> S,
        S: fmt::Display,
    {
        return self.map_err(|err| CodecError::Usage(format!("{}: {err}", message())));
    }
}

pub struct GtaSaCodecs
{
    _private: (),
}

impl Default for GtaSaCodecs
{
    fn default() -> Self
    {
        return Self::new();
    }
}

impl GtaSaCodecs
{
    pub fn new() -> Self
    {
        return Self { _private: () };
    }

    pub fn radar_source_identity(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<String>, CodecError>
    {
        return radar::source_identity(install_root, grid);
    }

    pub fn radar_image(
        &self,
        install_root: &Path,
        grid: Option<[usize; 2]>,
    ) -> Result<Option<MapImage>, CodecError>
    {
        return radar::radar_image(install_root, grid);
    }

    pub fn knows_position_codec(&self, codec_id: &str) -> bool
    {
        return positions::knows_position_codec(codec_id);
    }

    pub fn position_source_identity(
        &self,
        install_root: &Path,
    ) -> Result<Option<String>, CodecError>
    {
        return positions::source_identity(install_root);
    }

    pub fn marker_positions(
        &self,
        codec_id: &str,
        install_root: &Path,
    ) -> Result<Option<Vec<[f64; 2]>>, CodecError>
    {
        return positions::marker_positions(codec_id, install_root);
    }
}
