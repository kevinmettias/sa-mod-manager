//! How a tile is kept on the graphics card, as one of a few strategies: the pixels as they
//! are, or compressed into fewer bytes at a cost in colour that can be measured. The window
//! asks for one by name (`SA_MOD_MANAGER_TILE_STORAGE`, or `--view tiles=<name>` for a
//! picture), and the same names are what the comparison in the tests runs.

mod bc1;
mod bc7;

use std::sync::Arc;

use eframe::egui::{Color32, ColorImage};
use eframe::wgpu;

/// One pixel: red, green, blue and alpha, as the bytes of the picture.
pub(crate) type Rgba = [u8; 4];

/// The name of the lossless strategy: the pixels as the picture has them.
#[allow(dead_code)]
pub(crate) const LOSSLESS: &str = "lossless";
/// The name of the near-lossless strategy: BC7 blocks in mode 6.
#[allow(dead_code)]
pub(crate) const NEAR_LOSSLESS: &str = "bc7";
/// The name of the quicker BC7 strategy: one fit of the line instead of three.
#[allow(dead_code)]
pub(crate) const QUICK_BC7: &str = "bc7-fast";
/// The name of the fast strategy: BC1 blocks, two colours and four shades between them.
#[allow(dead_code)]
pub(crate) const FAST: &str = "bc1";

/// One tile in the form the graphics card takes: the size of the texture it fills, in texels,
/// how its rows of bytes are laid out, and the bytes.
#[derive(Clone, Debug)]
pub(crate) struct EncodedTile
{
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes_per_row: u32,
    pub(crate) rows_per_image: u32,
    pub(crate) bytes: Vec<u8>,
}

/// One way of keeping tile pixels: the texture format and the encoder that turns a tile into
/// the bytes of that format.
pub(crate) trait TileStorageStrategy: Send + Sync
{
    /// Its name, for the settings and for telling the strategies apart.
    #[allow(dead_code)]
    fn id(&self) -> &'static str;

    /// The format its tiles have on the graphics card.
    fn format(&self) -> wgpu::TextureFormat;

    /// Whether a tile comes back as it was, with no pixel changed.
    fn is_lossless(&self) -> bool;

    /// Encode one tile, with its border, into its layer.
    fn encode(&self, image: &ColorImage) -> EncodedTile;
}

/// The pixels as they are.
pub(crate) struct LosslessRgba8;

impl TileStorageStrategy for LosslessRgba8
{
    fn id(&self) -> &'static str
    {
        return LOSSLESS;
    }

    fn format(&self) -> wgpu::TextureFormat
    {
        // The pixels are kept as they are in the picture, which is in gamma space, so the
        // shader reads them as they are and converts them itself.
        return wgpu::TextureFormat::Rgba8Unorm;
    }

    fn is_lossless(&self) -> bool
    {
        return true;
    }

    fn encode(&self, image: &ColorImage) -> EncodedTile
    {
        let width = u32::try_from(image.width()).unwrap_or(0);
        let height = u32::try_from(image.height()).unwrap_or(0);
        // The pixels are four bytes each in memory in the order the texture takes them.
        let bytes = image.as_raw().to_vec();
        return EncodedTile { width, height, bytes_per_row: width.saturating_mul(4), rows_per_image: height, bytes };
    }
}

/// BC7 blocks in mode 6: four times less memory and bandwidth than the pixels as they are,
/// at a quality close to them.
pub(crate) struct NearLosslessBc7;

impl TileStorageStrategy for NearLosslessBc7
{
    fn id(&self) -> &'static str
    {
        return NEAR_LOSSLESS;
    }

    fn format(&self) -> wgpu::TextureFormat
    {
        return wgpu::TextureFormat::Bc7RgbaUnorm;
    }

    fn is_lossless(&self) -> bool
    {
        return false;
    }

    fn encode(&self, image: &ColorImage) -> EncodedTile
    {
        return encode_blocks(image, bc7::encode_block);
    }
}

/// BC7 blocks in mode 6 with one fit of the line: a little quicker to encode than the
/// three-fit one, at a quality almost as close.
pub(crate) struct QuickBc7;

impl TileStorageStrategy for QuickBc7
{
    fn id(&self) -> &'static str
    {
        return QUICK_BC7;
    }

    fn format(&self) -> wgpu::TextureFormat
    {
        return wgpu::TextureFormat::Bc7RgbaUnorm;
    }

    fn is_lossless(&self) -> bool
    {
        return false;
    }

    fn encode(&self, image: &ColorImage) -> EncodedTile
    {
        return encode_blocks(image, |pixels| return bc7::encode_block_passes(pixels, 1));
    }
}

/// BC1 blocks: eight times less memory and bandwidth, two colours and four shades between
/// them, and no alpha but one bit.
pub(crate) struct FastBc1;

impl TileStorageStrategy for FastBc1
{
    fn id(&self) -> &'static str
    {
        return FAST;
    }

    fn format(&self) -> wgpu::TextureFormat
    {
        return wgpu::TextureFormat::Bc1RgbaUnorm;
    }

    fn is_lossless(&self) -> bool
    {
        return false;
    }

    fn encode(&self, image: &ColorImage) -> EncodedTile
    {
        return encode_blocks(image, bc1::encode_block);
    }
}

/// All the strategies, in the order they are named in the comparison.
#[cfg(test)]
pub(crate) fn all() -> Vec<Arc<dyn TileStorageStrategy>>
{
    return vec![Arc::new(LosslessRgba8), Arc::new(NearLosslessBc7), Arc::new(QuickBc7), Arc::new(FastBc1)];
}

/// The strategy of this name, or none when there is none.
pub(crate) fn by_name(name: &str) -> Option<Arc<dyn TileStorageStrategy>>
{
    return match name.trim().to_ascii_lowercase().as_str()
    {
        "lossless" | "rgba8" | "none" => Some(Arc::new(LosslessRgba8)),
        "bc7" | "near-lossless" => Some(Arc::new(NearLosslessBc7)),
        "bc7-fast" | "quick" => Some(Arc::new(QuickBc7)),
        "bc1" | "fast" => Some(Arc::new(FastBc1)),
        _ => None,
    };
}

/// The strategy the environment asks for, and the lossless one when it asks for none.
pub(crate) fn from_environment() -> Arc<dyn TileStorageStrategy>
{
    let chosen = std::env::var("SA_MOD_MANAGER_TILE_STORAGE").ok().and_then(|name| return by_name(&name));
    return chosen.unwrap_or_else(|| return Arc::new(LosslessRgba8));
}

/// Encode a tile in blocks of `SIDE` pixels: its rows and columns are padded to whole
/// blocks by repeating the last pixel of the row or column, and the padded size is what the
/// texture gets.
fn encode_blocks<const SIZE: usize>(image: &ColorImage, encode: impl Fn(&[Rgba; 16]) -> [u8; SIZE]) -> EncodedTile
{
    let (width, height) = (image.width(), image.height());
    let blocks_across = width.div_ceil(4);
    let blocks_down = height.div_ceil(4);
    let mut bytes: Vec<u8> = Vec::with_capacity(blocks_across.saturating_mul(blocks_down).saturating_mul(SIZE));
    for block_y in 0..blocks_down
    {
        for block_x in 0..blocks_across
        {
            bytes.extend_from_slice(&encode(&block_pixels(image, block_x, block_y)));
        }
    }
    return EncodedTile {
        width: u32::try_from(blocks_across.saturating_mul(4)).unwrap_or(0),
        height: u32::try_from(blocks_down.saturating_mul(4)).unwrap_or(0),
        bytes_per_row: u32::try_from(blocks_across.saturating_mul(SIZE)).unwrap_or(0),
        rows_per_image: u32::try_from(blocks_down).unwrap_or(0),
        bytes,
    };
}

/// The 16 pixels of one block, repeating the edge pixels where the picture ends before the block.
fn block_pixels(image: &ColorImage, block_x: usize, block_y: usize) -> [Rgba; 16]
{
    let [width, height] = [image.width().max(1), image.height().max(1)];
    let mut pixels = [[0_u8; 4]; 16];
    for (row, slots) in pixels.chunks_exact_mut(4).enumerate()
    {
        for (column, slot) in slots.iter_mut().enumerate()
        {
            let x = block_x.saturating_mul(4).saturating_add(column).min(width.saturating_sub(1));
            let y = block_y.saturating_mul(4).saturating_add(row).min(height.saturating_sub(1));
            *slot = image.pixels.get(y.saturating_mul(width).saturating_add(x)).copied().unwrap_or(Color32::TRANSPARENT).to_array();
        }
    }
    return pixels;
}

#[cfg(test)]
mod tests;
