//! SR3 pause-map texture reading from the interface VPP v6 archive.

use crate::capabilities::world_map::MapImage;
use crate::prelude::*;
use crate::adapter_codecs::volition_texture::{GekvFormat, GekvOffsets, decode_gekv_pixels, read_gekv_header};
use super::vpp;

const INTERFACE_ARCHIVE: &str = "interface.vpp_pc";
const VBM_VERSION: u32 = 13;
const VBM_HEADER_SIZE: usize = 0x76;

pub(super) fn map_image(
    install_root: &Path,
    name: &str,
) -> Result<Option<MapImage>, AppError>
{
    let (header, pixels, header_name) = read_map_parts(install_root, name)?;
    let (width, height) = read_gekv_header(
        &header,
        &header_name,
        &GekvFormat {
            version: VBM_VERSION,
            minimum_header_size: VBM_HEADER_SIZE,
            offsets: GekvOffsets {
                width: 0x20,
                height: 0x22,
                format: 0x24,
            },
        },
    )?;
    return decode_gekv_pixels(&pixels, width, height).map(Some);
}

pub(super) fn texture_source_identity(
    install_root: &Path,
    name: &str,
) -> Result<String, AppError>
{
    let (header, pixels, _) = read_map_parts(install_root, name)?;
    let mut combined = header;
    combined.extend_from_slice(&pixels);
    return Ok(sa_mod_manager_content_identity::sha256_bytes(&combined));
}

fn read_map_parts(
    install_root: &Path,
    name: &str,
) -> Result<(Vec<u8>, Vec<u8>, String), AppError>
{
    let archive_path = interface_archive_path(install_root);
    if !archive_path.is_file()
    {
        return Err(AppError::Usage(format!(
            "SR3 interface archive `{}` was not found",
            archive_path.display()
        )));
    }
    let archive = vpp::open_archive(&archive_path)?;
    let header_name = format!("{name}.cvbm_pc");
    let data_name = format!("{name}.gvbm_pc");
    let Some(header) = archive.read_entry(&header_name)? else
    {
        return Err(AppError::Usage(format!(
            "map texture header `{header_name}` was not found in {}",
            archive_path.display()
        )));
    };
    let Some(pixels) = archive.read_entry(&data_name)? else
    {
        return Err(AppError::Usage(format!(
            "map texture data `{data_name}` was not found in {}",
            archive_path.display()
        )));
    };
    return Ok((header, pixels, header_name));
}

fn interface_archive_path(install_root: &Path) -> PathBuf
{
    let cache = install_root
        .join("packfiles")
        .join("pc")
        .join("cache")
        .join(INTERFACE_ARCHIVE);
    if cache.is_file()
    {
        return cache;
    }
    return install_root.join(INTERFACE_ARCHIVE);
}
