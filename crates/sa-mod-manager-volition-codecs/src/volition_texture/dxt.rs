//! Decoding DXT1, DXT3 and DXT5 blocks to RGBA.
//!
//! Pixels are written a whole row at a time across a row of blocks, because the
//! decoder runs in an interpreted sandbox and the maps have millions of pixels.

use crate::prelude::*;

/// Pixels along one side of a block.
const BLOCK_SIDE: usize = 4;
const DXT1_BLOCK_BYTES: usize = 8;
/// A DXT3 or DXT5 block: eight bytes of alpha, then those of a DXT1 block.
const DXT5_BLOCK_BYTES: usize = 16;
const RGBA_BYTES: usize = 4;

/// One block, unpacked far enough to write its four pixel rows.
struct Block
{
    colors: [[u8; 4]; 4],
    /// One byte per pixel row, two bits per pixel, leftmost pixel in the low bits.
    selectors: [u8; 4],
    alpha: Option<BlockAlpha>,
}

/// The separate alpha of a DXT3 or DXT5 block.
struct BlockAlpha
{
    levels: [u8; 16],
    /// `bits` per pixel, first pixel in the low bits.
    selectors: u64,
    bits: u32,
}

pub fn decode_dxt1(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AppError>
{
    return decode(data, width, height, "DXT1", |block: &[u8; DXT1_BLOCK_BYTES]| {
        return Block {
            colors: dxt1_palette(block),
            selectors: color_selectors(block),
            alpha: None,
        };
    });
}

pub fn decode_dxt3(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AppError>
{
    return decode(data, width, height, "DXT3", |block| return with_alpha(block, BlockAlpha::read_plain));
}

pub fn decode_dxt5(data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AppError>
{
    return decode(data, width, height, "DXT5", |block| return with_alpha(block, BlockAlpha::read));
}

fn with_alpha(block: &[u8; DXT5_BLOCK_BYTES], read_alpha: impl Fn(&[u8]) -> BlockAlpha) -> Block
{
    let (alpha, color) = block.split_at(DXT1_BLOCK_BYTES);
    return Block {
        colors: four_color_palette(color),
        selectors: color_selectors(color),
        alpha: Some(read_alpha(alpha)),
    };
}

fn decode<const BLOCK_BYTES: usize>(
    data: &[u8],
    width: u32,
    height: u32,
    label: &str,
    unpack: impl Fn(&[u8; BLOCK_BYTES]) -> Block,
) -> Result<Vec<u8>, AppError>
{
    let overflow = || AppError::Usage(format!("{label} image dimensions overflow"));
    let columns = usize::try_from(width).map_err(|_| overflow())?;
    let rows = usize::try_from(height).map_err(|_| overflow())?;
    let row_bytes = columns.checked_mul(RGBA_BYTES).ok_or_else(overflow)?;
    let image_bytes = row_bytes.checked_mul(rows).ok_or_else(overflow)?;
    let block_columns = columns.div_ceil(BLOCK_SIDE);
    let block_row_bytes = block_columns.checked_mul(BLOCK_BYTES).ok_or_else(overflow)?;
    let packed_bytes = block_row_bytes
        .checked_mul(rows.div_ceil(BLOCK_SIDE))
        .ok_or_else(overflow)?;
    let packed = data
        .get(..packed_bytes)
        .ok_or_else(|| AppError::Usage(format!("truncated {label} pixel data")))?;
    let mut rgba = vec![0u8; image_bytes];
    if image_bytes == 0
    {
        return Ok(rgba);
    }
    let mut blocks: Vec<Block> = Vec::with_capacity(block_columns);
    for (block_row, band) in packed
        .chunks_exact(block_row_bytes)
        .zip(rgba.chunks_mut(row_bytes.saturating_mul(BLOCK_SIDE)))
    {
        blocks.clear();
        blocks.extend(block_row.as_chunks::<BLOCK_BYTES>().0.iter().map(&unpack));
        for (line, pixel_row) in band.chunks_exact_mut(row_bytes).enumerate()
        {
            write_line(pixel_row, &blocks, line);
        }
    }
    return Ok(rgba);
}

/// Write one pixel row of a row of blocks. `line` is the pixel row inside the
/// blocks, `0..4`; a block cut by the right edge writes only its visible part.
fn write_line(pixel_row: &mut [u8], blocks: &[Block], line: usize)
{
    for (texels, block) in pixel_row.chunks_mut(BLOCK_SIDE * RGBA_BYTES).zip(blocks)
    {
        let mut selectors = block.selectors.get(line).copied().unwrap_or(0);
        for texel in texels.as_chunks_mut::<RGBA_BYTES>().0
        {
            *texel = block
                .colors
                .get(usize::from(selectors & 3))
                .copied()
                .unwrap_or_default();
            selectors >>= 2;
        }
        if let Some(alpha) = &block.alpha
        {
            alpha.write_line(texels, line);
        }
    }
}

fn color_selectors(color_block: &[u8]) -> [u8; 4]
{
    return color_block
        .get(4..8)
        .and_then(|rows| <[u8; 4]>::try_from(rows).ok())
        .unwrap_or_default();
}

impl BlockAlpha
{
    /// Sixteen steps of alpha, four bits for each pixel.
    fn read_plain(block: &[u8]) -> Self
    {
        // Four bits stretched to eight: 0 is 0 and 15 is 255.
        const STEPS: [u8; 16] = [0, 17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255];
        let selectors = <[u8; 8]>::try_from(block).unwrap_or_default();
        return Self { levels: STEPS, selectors: u64::from_le_bytes(selectors), bits: 4 };
    }

    /// Two alpha levels, then sixteen three-bit selectors.
    fn read(block: &[u8]) -> Self
    {
        let mut bits = [0u8; 8];
        for (target, source) in bits.iter_mut().zip(block.iter().skip(2))
        {
            *target = *source;
        }
        let mixed = alpha_levels(block.first().copied().unwrap_or(0), block.get(1).copied().unwrap_or(0));
        let mut levels = [0u8; 16];
        for (level, mixed) in levels.iter_mut().zip(mixed)
        {
            *level = mixed;
        }
        return Self { levels, selectors: u64::from_le_bytes(bits), bits: 3 };
    }

    fn write_line(&self, texels: &mut [u8], line: usize)
    {
        // Four pixels a row. `line` is below four, so the shift stays below 64.
        let shift = u32::try_from(line).unwrap_or(0).saturating_mul(self.bits).saturating_mul(4);
        let mut selectors = self.selectors.checked_shr(shift).unwrap_or(0);
        let mask = if self.bits == 4 { 15 } else { 7 };
        for texel in texels.as_chunks_mut::<RGBA_BYTES>().0
        {
            let level = usize::try_from(selectors & mask).unwrap_or(0);
            texel[3] = self.levels.get(level).copied().unwrap_or(0);
            selectors = selectors.checked_shr(self.bits).unwrap_or(0);
        }
    }
}

/// The eight alpha values of a DXT5 block: its two levels and the steps between
/// them, or four steps with 0 and 255 when the first level is not the larger.
fn alpha_levels(first: u8, second: u8) -> [u8; 8]
{
    let steps: u32 = if first > second { 7 } else { 5 };
    let mut levels = [first, second, 0, 0, 0, 0, 0, 255];
    for (step, level) in (1..steps).zip(levels.iter_mut().skip(2))
    {
        let mixed = u32::from(first)
            .saturating_mul(steps.saturating_sub(step))
            .saturating_add(u32::from(second).saturating_mul(step));
        *level = u8::try_from(mixed.checked_div(steps).unwrap_or(0)).unwrap_or(u8::MAX);
    }
    return levels;
}

/// The colours of a DXT1 block, which has transparent black for its fourth
/// colour when the first endpoint is not the larger.
fn dxt1_palette(block: &[u8]) -> [[u8; 4]; 4]
{
    if read_u16(block, 0) > read_u16(block, 2)
    {
        return four_color_palette(block);
    }
    let (first, second) = endpoints(block);
    return [
        opaque(first),
        opaque(second),
        opaque(mix_rgb(first, second, [1, 1])),
        [0; 4],
    ];
}

/// The two endpoint colours and the two colours between them.
fn four_color_palette(block: &[u8]) -> [[u8; 4]; 4]
{
    let (first, second) = endpoints(block);
    return [
        opaque(first),
        opaque(second),
        opaque(mix_rgb(first, second, [2, 1])),
        opaque(mix_rgb(first, second, [1, 2])),
    ];
}

fn endpoints(block: &[u8]) -> ([u8; 3], [u8; 3])
{
    return (
        decode_rgb565_color(read_u16(block, 0).unwrap_or(0)),
        decode_rgb565_color(read_u16(block, 2).unwrap_or(0)),
    );
}

fn opaque([red, green, blue]: [u8; 3]) -> [u8; 4]
{
    return [red, green, blue, u8::MAX];
}

fn decode_rgb565_color(color: u16) -> [u8; 3]
{
    // Five or six bits stretched to eight, rounded to the nearest value.
    let expand = |component: u16, largest: u16| -> u8
    {
        let scaled = component
            .saturating_mul(255)
            .saturating_add(largest / 2)
            .checked_div(largest)
            .unwrap_or(0);
        return u8::try_from(scaled).unwrap_or(u8::MAX);
    };
    return [
        expand((color >> 11) & 0x1f, 0x1f),
        expand((color >> 5) & 0x3f, 0x3f),
        expand(color & 0x1f, 0x1f),
    ];
}

fn mix_rgb(first: [u8; 3], second: [u8; 3], weights: [u16; 2]) -> [u8; 3]
{
    let [first_weight, second_weight] = weights;
    let total = first_weight.saturating_add(second_weight);
    let mut mixed = [0u8; 3];
    for ((target, first), second) in mixed.iter_mut().zip(first).zip(second)
    {
        let sum = u16::from(first)
            .saturating_mul(first_weight)
            .saturating_add(u16::from(second).saturating_mul(second_weight));
        *target = u8::try_from(sum.checked_div(total).unwrap_or(0)).unwrap_or(u8::MAX);
    }
    return mixed;
}

#[cfg(test)]
mod tests;
