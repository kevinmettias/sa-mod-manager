//! The two block-compressed pixel formats the map tiles use.

use super::resource::TextureData;

pub(super) const RGBA_BYTES: usize = 4;
const BLOCK_SIDE: usize = 4;
const COLOUR_BYTES: usize = 8;
const ALPHA_BYTES: usize = 8;
const TRANSPARENT: [u8; RGBA_BYTES] = [0; RGBA_BYTES];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PixelFormat
{
    Bc1,
    Bc3,
}

impl PixelFormat
{
    /// The format a texture record's DXGI code names.
    pub(super) fn from_code(code: u8) -> Option<Self>
    {
        return match code
        {
            0x47 | 0x48 => Some(Self::Bc1),
            0x4d | 0x4e => Some(Self::Bc3),
            _ => None,
        };
    }

    /// The format that the four letters in a texture record of the older game name.
    pub(super) fn from_letters(letters: [u8; 4]) -> Option<Self>
    {
        return match &letters
        {
            b"DXT1" => Some(Self::Bc1),
            b"DXT5" => Some(Self::Bc3),
            _ => None,
        };
    }

    pub(super) fn block_bytes(self) -> usize
    {
        return match self
        {
            Self::Bc1 => COLOUR_BYTES,
            Self::Bc3 => ALPHA_BYTES.saturating_add(COLOUR_BYTES),
        };
    }
}

/// Decode a texture to RGBA. `None` when its blocks do not fill its size.
pub(super) fn decode_blocks(texture: &TextureData) -> Option<Vec<u8>>
{
    let block_bytes = texture.format.block_bytes();
    let row_bytes = texture.width.checked_mul(RGBA_BYTES)?;
    let packed_row = texture.width.checked_div(BLOCK_SIDE)?.checked_mul(block_bytes)?;
    let mut rgba = vec![0u8; row_bytes.checked_mul(texture.height)?];
    let mut packed_rows = texture.blocks.chunks_exact(packed_row);
    for band in rgba.chunks_exact_mut(row_bytes.checked_mul(BLOCK_SIDE)?)
    {
        let packed = packed_rows.next()?;
        for (column, block) in packed.chunks_exact(block_bytes).enumerate()
        {
            let pixels = decode_block(block, texture.format)?;
            let left = column.checked_mul(BLOCK_SIDE)?.checked_mul(RGBA_BYTES)?;
            let lines = band.chunks_exact_mut(row_bytes);
            for (line, source) in lines.zip(pixels.as_chunks::<BLOCK_SIDE>().0)
            {
                let target = line.get_mut(left..)?.as_chunks_mut::<RGBA_BYTES>().0;
                for (slot, pixel) in target.iter_mut().zip(source)
                {
                    *slot = *pixel;
                }
            }
        }
    }
    return Some(rgba);
}

pub(super) fn decode_block(block: &[u8], format: PixelFormat) -> Option<[[u8; RGBA_BYTES]; 16]>
{
    if format == PixelFormat::Bc1
    {
        return decode_colours(block, false);
    }
    let (alphas, colours) = block.split_at_checked(ALPHA_BYTES)?;
    let mut pixels = decode_colours(colours, true)?;
    for (pixel, alpha) in pixels.iter_mut().zip(decode_alphas(alphas)?)
    {
        let [_, _, _, slot] = pixel;
        *slot = alpha;
    }
    return Some(pixels);
}

/// Two end colours and sixteen 2-bit choices. A BC1 block whose first colour is
/// not the larger has one middle colour and a transparent one; a BC3 block
/// always has two middle colours.
fn decode_colours(block: &[u8], always_four: bool) -> Option<[[u8; RGBA_BYTES]; 16]>
{
    let [a, b, c, d, choices @ ..] = *block.first_chunk::<COLOUR_BYTES>()?;
    let first = u16::from_le_bytes([a, b]);
    let second = u16::from_le_bytes([c, d]);
    let choices = u32::from_le_bytes(choices);
    let (start, end) = (expand_565(first), expand_565(second));
    let palette = if always_four || first > second
    {
        [start, end, mix(start, end, 2, 1), mix(start, end, 1, 2)]
    }
    else
    {
        [start, end, mix(start, end, 1, 1), TRANSPARENT]
    };
    let mut pixels = [TRANSPARENT; 16];
    for (index, pixel) in (0u32..).zip(pixels.iter_mut())
    {
        let choice = choices.checked_shr(index.checked_mul(2)?)? & 0b11;
        *pixel = palette.get(usize::try_from(choice).ok()?).copied()?;
    }
    return Some(pixels);
}

/// Two end values and sixteen 3-bit choices.
fn decode_alphas(block: &[u8]) -> Option<[u8; 16]>
{
    let bits = u64::from_le_bytes(*block.first_chunk::<ALPHA_BYTES>()?);
    let [first, second] = *block.first_chunk::<2>()?;
    let steps: u32 = if first > second { 7 } else { 5 };
    let mut palette = [first, second, 0, 0, 0, 0, 0, u8::MAX];
    for (weight, slot) in (1..steps).zip(palette.iter_mut().skip(2))
    {
        let near = u32::from(first).checked_mul(steps.checked_sub(weight)?)?;
        let far = u32::from(second).checked_mul(weight)?;
        *slot = u8::try_from(near.checked_add(far)?.checked_div(steps)?).ok()?;
    }
    let mut alphas = [0u8; 16];
    for (index, alpha) in (0u32..).zip(alphas.iter_mut())
    {
        let choice = bits.checked_shr(index.checked_mul(3)?.checked_add(16)?)? & 0b111;
        *alpha = palette.get(usize::try_from(choice).ok()?).copied()?;
    }
    return Some(alphas);
}

fn expand_565(colour: u16) -> [u8; RGBA_BYTES]
{
    let [low, high] = colour.to_le_bytes();
    let red = high >> 3;
    let green = ((high & 0b111) << 3) | (low >> 5);
    let blue = low & 0b1_1111;
    return [
        (red << 3) | (red >> 2),
        (green << 2) | (green >> 4),
        (blue << 3) | (blue >> 2),
        u8::MAX,
    ];
}

fn mix(
    start: [u8; RGBA_BYTES],
    end: [u8; RGBA_BYTES],
    start_weight: u16,
    end_weight: u16,
) -> [u8; RGBA_BYTES]
{
    let total = start_weight.saturating_add(end_weight);
    let mut mixed = [0u8; RGBA_BYTES];
    for ((slot, start), end) in mixed.iter_mut().zip(start).zip(end)
    {
        let sum = u16::from(start)
            .saturating_mul(start_weight)
            .saturating_add(u16::from(end).saturating_mul(end_weight));
        *slot = u8::try_from(sum.checked_div(total).unwrap_or(0)).unwrap_or(u8::MAX);
    }
    return mixed;
}
