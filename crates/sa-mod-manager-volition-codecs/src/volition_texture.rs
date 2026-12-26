//! Shared Volition texture helpers: GEKV headers and the pixels they describe.

use crate::prelude::*;

mod dxt;

pub use dxt::{decode_dxt1, decode_dxt5};

/// Byte offsets of the dimensions and pixel format in a GEKV header variant.
pub struct GekvOffsets
{
    pub width: usize,
    pub height: usize,
    pub format: usize,
}

pub struct GekvFormat
{
    pub version: u32,
    pub minimum_header_size: usize,
    pub offsets: GekvOffsets,
}

/// The pixel formats this crate decodes, by their number in a GEKV header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat
{
    Dxt1,
    Dxt5,
}

impl PixelFormat
{
    fn from_number(number: u16) -> Option<Self>
    {
        return match number
        {
            400 => Some(Self::Dxt1),
            402 => Some(Self::Dxt5),
            _ => None,
        };
    }
}

/// What a GEKV header says about its pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GekvTexture
{
    pub width: u16,
    pub height: u16,
    pub pixel_format: PixelFormat,
}

/// Validate a GEKV header and return the dimensions and pixel format.
pub fn read_gekv_header(
    header: &[u8],
    label: &str,
    format: &GekvFormat,
) -> Result<GekvTexture, AppError>
{
    if header.get(..4) != Some(b"GEKV".as_slice())
    {
        return Err(AppError::Usage(format!(
            "texture header `{label}` is not a GEKV texture"
        )));
    }
    let truncated = || AppError::Usage(format!("texture header `{label}` is truncated"));
    let found_version = read_u32(header, 4).ok_or_else(truncated)?;
    if found_version != format.version
    {
        return Err(AppError::Usage(format!(
            "texture header `{label}` uses unsupported GEKV version {found_version}"
        )));
    }
    let header_size = read_u32(header, 8).ok_or_else(truncated)?;
    if usize::try_from(header_size).unwrap_or(0) < format.minimum_header_size
    {
        return Err(AppError::Usage(format!(
            "texture header `{label}` is shorter than the {}-byte GEKV header",
            format.minimum_header_size
        )));
    }
    let width = read_u16(header, format.offsets.width).ok_or_else(truncated)?;
    let height = read_u16(header, format.offsets.height).ok_or_else(truncated)?;
    let number = read_u16(header, format.offsets.format).ok_or_else(truncated)?;
    let pixel_format = PixelFormat::from_number(number).ok_or_else(|| {
        AppError::Usage(format!(
            "texture `{label}` uses unsupported pixel format {number}; only DXT1 (400) and DXT5 (402) are supported"
        ))
    })?;
    return Ok(GekvTexture {
        width,
        height,
        pixel_format,
    });
}

pub fn decode_gekv_pixels(pixels: &[u8], texture: &GekvTexture) -> Result<MapImage, AppError>
{
    let width = u32::from(texture.width);
    let height = u32::from(texture.height);
    let rgba = match texture.pixel_format
    {
        PixelFormat::Dxt1 => decode_dxt1(pixels, width, height)?,
        PixelFormat::Dxt5 => decode_dxt5(pixels, width, height)?,
    };
    return Ok(MapImage {
        width,
        height,
        rgba,
    });
}
