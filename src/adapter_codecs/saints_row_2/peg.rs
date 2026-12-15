//! `.peg_pc` texture reading for the pause-map image.

use crate::capabilities::world_map::MapImage;
use crate::prelude::*;
use super::vpp::read_effective_file;
use crate::adapter_codecs::volition_texture::{GekvFormat, GekvOffsets, decode_gekv_pixels, read_gekv_header};


pub(super) fn map_image(install_root: &Path, name: &str) -> Result<Option<MapImage>, AppError>
{
    let header_name = format!("{name}.peg_pc");
    let Some(bytes) = read_effective_file(install_root, &header_name)? else
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` was not found in Mods or .vpp_pc archives under {}",
            install_root.display()
        )));
    };
    let image = decode_gekv(install_root, &header_name, &bytes)?;
    return Ok(Some(image));
}

pub(super) fn texture_source_identity(
    install_root: &Path,
    name: &str,
) -> Result<String, AppError>
{
    let header_name = format!("{name}.peg_pc");
    let data_name = format!("{name}.g_peg_pc");
    let Some(header) = read_effective_file(install_root, &header_name)? else
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` was not found in Mods or .vpp_pc archives under {}",
            install_root.display()
        )));
    };
    let Some(data) = read_effective_file(install_root, &data_name)? else
    {
        return Err(AppError::Usage(format!(
            "texture pixel data `{data_name}` was not found in Mods or .vpp_pc archives under {}",
            install_root.display()
        )));
    };
    let mut combined = header;
    combined.extend_from_slice(&data);
    return Ok(sa_mod_manager_content_identity::sha256_bytes(&combined));
}

fn decode_gekv(install_root: &Path, header_name: &str, bytes: &[u8]) -> Result<MapImage, AppError>
{
    let (width, height) = read_gekv_header(
        bytes,
        header_name,
        &GekvFormat {
            version: 10,
            minimum_header_size: 0x5e,
            offsets: GekvOffsets {
                width: 0x1c,
                height: 0x1e,
                format: 0x20,
            },
        },
    )?;
    let Some(data_name) = sibling_data_name(header_name) else
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` has no `.peg_pc` suffix"
        )));
    };
    let Some(pixels) = read_effective_file(install_root, &data_name)? else
    {
        return Err(AppError::Usage(format!(
            "texture pixel data `{data_name}` was not found in Mods or .vpp_pc archives under {}",
            install_root.display()
        )));
    };
    return decode_gekv_pixels(&pixels, width, height);
}

fn sibling_data_name(header_name: &str) -> Option<String>
{
    let lower = header_name.to_ascii_lowercase();
    if !lower.ends_with(".peg_pc")
    {
        return None;
    }
    let stem_len = lower.len().checked_sub(".peg_pc".len())?;
    let stem = header_name.get(..stem_len)?;
    return Some(format!("{stem}.g_peg_pc"));
}
