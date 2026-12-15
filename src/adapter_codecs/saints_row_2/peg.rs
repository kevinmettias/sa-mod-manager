//! `.peg_pc` texture reading for the pause-map image.

use crate::capabilities::world_map::MapImage;
use crate::prelude::*;
use super::vpp::read_effective_file;

const GEKV_MAGIC: &[u8; 4] = b"GEKV";
const GEKV_VERSION: u32 = 10;
const GEKV_HEADER_SIZE: usize = 0x5e;
const DXT1_FORMAT: u16 = 400;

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
    if bytes.get(..4) != Some(GEKV_MAGIC.as_slice())
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` is not a GEKV texture"
        )));
    }
    let version = read_u32(bytes, 4)
        .ok_or_else(|| AppError::Usage(format!("texture header `{header_name}` is truncated")))?;
    if version != GEKV_VERSION
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` uses unsupported GEKV version {version}"
        )));
    }
    let header_size = read_u32(bytes, 8)
        .ok_or_else(|| AppError::Usage(format!("texture header `{header_name}` is truncated")))?;
    if usize::try_from(header_size).unwrap_or(0) < GEKV_HEADER_SIZE
    {
        return Err(AppError::Usage(format!(
            "texture header `{header_name}` is shorter than the {GEKV_HEADER_SIZE}-byte GEKV header"
        )));
    }
    let width = read_u16(bytes, 0x1c)
        .ok_or_else(|| AppError::Usage(format!("texture header `{header_name}` is truncated")))?;
    let height = read_u16(bytes, 0x1e)
        .ok_or_else(|| AppError::Usage(format!("texture header `{header_name}` is truncated")))?;
    let format = read_u16(bytes, 0x20)
        .ok_or_else(|| AppError::Usage(format!("texture header `{header_name}` is truncated")))?;
    if format != DXT1_FORMAT
    {
        return Err(AppError::Usage(format!(
            "texture `{header_name}` uses unsupported pixel format {format}; only DXT1 (400) is supported"
        )));
    }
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
    let rgba = decode_dxt1(&pixels, u32::from(width), u32::from(height))?;
    return Ok(MapImage {
        width: u32::from(width),
        height: u32::from(height),
        rgba,
    });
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

fn decode_dxt1(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AppError>
{
    let width_usize = usize::try_from(width)
        .map_err(|_| AppError::Usage("DXT1 width too large".to_string()))?;
    let height_usize = usize::try_from(height)
        .map_err(|_| AppError::Usage("DXT1 height too large".to_string()))?;
    let pixels = width_usize
        .checked_mul(height_usize)
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| AppError::Usage("DXT1 image dimensions overflow".to_string()))?;
    let blocks_x = width_usize
        .checked_add(3)
        .and_then(|value| value.checked_div(4))
        .unwrap_or(0);
    let blocks_y = height_usize
        .checked_add(3)
        .and_then(|value| value.checked_div(4))
        .unwrap_or(0);
    let blocks = blocks_x
        .checked_mul(blocks_y)
        .and_then(|count| count.checked_mul(8))
        .ok_or_else(|| AppError::Usage("DXT1 block count overflows".to_string()))?;
    let source = data
        .get(..blocks)
        .ok_or_else(|| AppError::Usage("truncated DXT1 pixel data".to_string()))?;
    let mut rgba = vec![0u8; pixels];
    let mut block_index = 0usize;
    for block_row in 0..blocks_y
    {
        for block_col in 0..blocks_x
        {
            let start = block_index
                .checked_mul(8)
                .ok_or_else(|| AppError::Usage("DXT1 block offset overflows".to_string()))?;
            let block = source
                .get(start..start.saturating_add(8))
                .ok_or_else(|| AppError::Usage("truncated DXT1 block".to_string()))?;
            let mut canvas = DxtCanvas {
                rgba: &mut rgba,
                width: width_usize,
                height: height_usize,
            };
            write_dxt1_block(
                &mut canvas,
                block,
                [block_col.saturating_mul(4), block_row.saturating_mul(4)],
            );
            block_index = block_index.saturating_add(1);
        }
    }
    return Ok(rgba);
}

struct DxtCanvas<'a>
{
    rgba: &'a mut [u8],
    width: usize,
    height: usize,
}

fn write_dxt1_block(canvas: &mut DxtCanvas<'_>, block: &[u8], origin: [usize; 2])
{
    let [origin_x, origin_y] = origin;
    let palette = dxt1_palette(block);
    let Some(indices) = block.get(4..8).and_then(|slice| <[u8; 4]>::try_from(slice).ok())
    else
    {
        return;
    };
    let index_bits = u32::from_le_bytes(indices);
    for row in 0..4usize
    {
        let y = origin_y.saturating_add(row);
        if y >= canvas.height
        {
            continue;
        }
        for column in 0..4usize
        {
            let x = origin_x.saturating_add(column);
            if x >= canvas.width
            {
                continue;
            }
            let shift = column.saturating_mul(2);
            let selector = index_bits.checked_shr(u32::try_from(shift).unwrap_or(0)).unwrap_or(0) & 3;
            let color_index = usize::try_from(selector).unwrap_or(0);
            let Some(color) = palette.get(color_index) else
            {
                continue;
            };
            let pixel = y
                .checked_mul(canvas.width)
                .and_then(|row_start| row_start.checked_add(x))
                .and_then(|index| index.checked_mul(4));
            if let Some(slot) = pixel.and_then(|offset| canvas.rgba.get_mut(offset..offset.saturating_add(4)))
            {
                slot.copy_from_slice(color);
            }
        }
    }
}

fn dxt1_palette(block: &[u8]) -> [[u8; 4]; 4]
{
    let color0 = read_u16(block, 0).unwrap_or(0);
    let color1 = read_u16(block, 2).unwrap_or(0);
    let rgb0 = decode_rgb565_color(color0);
    let rgb1 = decode_rgb565_color(color1);
    let mut palette = [[0u8; 4]; 4];
    if let Some(entry) = palette.get_mut(0)
    {
        *entry = [rgb0[0], rgb0[1], rgb0[2], 255];
    }
    if let Some(entry) = palette.get_mut(1)
    {
        *entry = [rgb1[0], rgb1[1], rgb1[2], 255];
    }
    let (color2, color3, alpha3) = if color0 > color1
    {
        (
            mix_rgb(rgb0, rgb1, [2, 1, 3]),
            mix_rgb(rgb0, rgb1, [1, 2, 3]),
            255u8,
        )
    }
    else
    {
        (
            mix_rgb(rgb0, rgb1, [1, 1, 2]),
            [0u8, 0, 0],
            0u8,
        )
    };
    if let Some(entry) = palette.get_mut(2)
    {
        *entry = [color2[0], color2[1], color2[2], 255];
    }
    if let Some(entry) = palette.get_mut(3)
    {
        *entry = [color3[0], color3[1], color3[2], alpha3];
    }
    return palette;
}

fn decode_rgb565_color(color: u16) -> [u8; 3]
{
    let red5 = (color >> 11) & 0x1f;
    let green6 = (color >> 5) & 0x3f;
    let blue5 = color & 0x1f;
    let convert = |component: u16, bits: u32| -> u8
    {
        let max = 1u32.checked_shl(bits).unwrap_or(1).saturating_sub(1);
        let round = max.checked_shr(1).unwrap_or(0);
        let rounded = u32::from(component)
            .saturating_mul(255)
            .saturating_add(round);
        return u8::try_from(rounded.checked_div(max).unwrap_or(0)).unwrap_or(0);
    };
    return [convert(red5, 5), convert(green6, 6), convert(blue5, 5)];
}

fn mix_rgb(left: [u8; 3], right: [u8; 3], weights: [u32; 3]) -> [u8; 3]
{
    let left_weight = weights.first().copied().unwrap_or(0);
    let right_weight = weights.get(1).copied().unwrap_or(0);
    let scale = weights.get(2).copied().unwrap_or(1);
    let mix = |a: u8, b: u8| -> u8
    {
        let value = u32::from(a)
            .saturating_mul(left_weight)
            .saturating_add(u32::from(b).saturating_mul(right_weight))
            .checked_div(scale)
            .unwrap_or(0);
        return u8::try_from(value).unwrap_or(0);
    };
    let (Some(&left_red), Some(&right_red), Some(&left_green), Some(&right_green), Some(&left_blue), Some(&right_blue)) = (
        left.first(),
        right.first(),
        left.get(1),
        right.get(1),
        left.get(2),
        right.get(2),
    ) else
    {
        return [0; 3];
    };
    return [
        mix(left_red, right_red),
        mix(left_green, right_green),
        mix(left_blue, right_blue),
    ];
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 4] = slice.try_into().ok()?;
    return Some(u32::from_le_bytes(array));
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    let array: [u8; 2] = slice.try_into().ok()?;
    return Some(u16::from_le_bytes(array));
}
