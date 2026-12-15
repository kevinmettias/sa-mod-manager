//! `.peg_pc` texture reading for the pause-map image.

use crate::capabilities::world_map::MapImage;
use crate::prelude::*;
use super::vpp::{effective_file_names, read_effective_file};

const PEG_MAGIC: &[u8; 4] = b"PEGC";

pub(super) fn find_map_texture_name(install_root: &Path) -> Result<Option<String>, AppError>
{
    let mut names = effective_file_names(install_root)?;
    names.sort();
    for name in names
    {
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".peg_pc") && lower.contains("map")
        {
            return Ok(Some(name));
        }
    }
    return Ok(None);
}

pub(super) fn map_image(install_root: &Path) -> Result<Option<MapImage>, AppError>
{
    let Some(name) = find_map_texture_name(install_root)? else
    {
        return Ok(None);
    };
    let Some(bytes) = read_effective_file(install_root, &name)? else
    {
        return Ok(None);
    };
    return decode_image(&bytes);
}

fn decode_image(bytes: &[u8]) -> Result<Option<MapImage>, AppError>
{
    if bytes.get(..4) == Some(PEG_MAGIC.as_slice())
    {
        let width = read_u32(bytes, 4).ok_or_else(|| AppError::Usage("truncated PEGC width".to_string()))?;
        let height = read_u32(bytes, 8).ok_or_else(|| AppError::Usage("truncated PEGC height".to_string()))?;
        let expected = usize::try_from(width)
            .ok()
            .and_then(|width| usize::try_from(height).ok().and_then(|height| width.checked_mul(height)))
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| AppError::Usage("PEGC texture dimensions overflow".to_string()))?;
        let rgba = bytes
            .get(12..12usize.saturating_add(expected))
            .ok_or_else(|| AppError::Usage("truncated PEGC pixel data".to_string()))?
            .to_vec();
        return Ok(Some(MapImage {
            width,
            height,
            rgba,
        }));
    }
    let Ok(image) = image::load_from_memory(bytes) else
    {
        return Ok(None);
    };
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    return Ok(Some(MapImage {
        width,
        height,
        rgba: rgba.into_raw(),
    }));
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}
