//! Texture pixels decoded strip by strip into one shared map canvas, so
//! neither the packed nor the unpacked texture is ever held whole.

use crate::resource::ResourceReader;
use crate::texture_dictionary::Texture;
use crate::{CodecError, FileSource, MapImage, to_usize};

const D3DFMT_A8R8G8B8: u32 = 21;
const BLOCK_SIDE: usize = 4;
const RGBA_BYTES: usize = 4;
const BLOCK_ROW_BYTES: usize = BLOCK_SIDE * RGBA_BYTES;
const BLACK: [u8; RGBA_BYTES] = [0, 0, 0, 255];

/// The pixel formats map textures are stored in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat
{
    Dxt1,
    Dxt3,
    Dxt5,
    A8R8G8B8,
}

impl PixelFormat
{
    /// A Direct3D 9 format: a four-character code or an enumeration value.
    pub(crate) fn from_code(code: u32) -> Option<Self>
    {
        return match &code.to_le_bytes()
        {
            b"DXT1" => Some(Self::Dxt1),
            b"DXT3" => Some(Self::Dxt3),
            b"DXT5" => Some(Self::Dxt5),
            _ if code == D3DFMT_A8R8G8B8 => Some(Self::A8R8G8B8),
            _ => None,
        };
    }

    /// Pixel rows stored together.
    fn strip_rows(self) -> usize
    {
        return match self
        {
            Self::Dxt1 | Self::Dxt3 | Self::Dxt5 => BLOCK_SIDE,
            Self::A8R8G8B8 => 1,
        };
    }

    fn block_bytes(self) -> usize
    {
        return match self
        {
            Self::Dxt1 => 8,
            Self::Dxt3 | Self::Dxt5 => 16,
            Self::A8R8G8B8 => RGBA_BYTES,
        };
    }
}

/// Where one square texture goes, in map pixels, x then y.
pub(crate) struct Placement
{
    /// The top-left corner of the texture's cell.
    pub(crate) origin: [usize; 2],
    /// How far the picture moves right and down inside its cell. What moves
    /// out is dropped, and what it leaves free stays black.
    pub(crate) shift: [isize; 2],
}

/// The stitched map, opaque black where no texture is placed. `reduction` map
/// pixels become one canvas pixel on both axes.
pub(crate) struct MapCanvas
{
    side: usize,
    reduction: usize,
    rgba: Vec<u8>,
}

impl MapCanvas
{
    /// A canvas for a square map, reduced by the smallest power of two that
    /// fits it in `max_side`.
    pub(crate) fn new(map_side: u32, max_side: u32) -> Result<Self, CodecError>
    {
        let mut reduction = 1u32;
        while map_side.div_ceil(reduction) > max_side.max(1)
        {
            reduction = reduction.saturating_mul(2);
        }
        if !map_side.is_multiple_of(reduction)
        {
            return Err(CodecError::new(format!(
                "a {map_side}-pixel map cannot be reduced to {max_side} pixels"
            )));
        }
        let side = to_usize(map_side.div_ceil(reduction))?;
        let pixels = side
            .checked_mul(side)
            .ok_or_else(|| CodecError::new("the map image is too large"))?;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(pixels.saturating_mul(RGBA_BYTES)).map_err(|_| {
            return CodecError::new(format!("no memory for a {side}x{side} map image"));
        })?;
        for _ in 0..pixels
        {
            rgba.extend_from_slice(&BLACK);
        }
        return Ok(Self { side, reduction: to_usize(reduction)?, rgba });
    }

    pub(crate) fn into_image(self) -> Result<MapImage, CodecError>
    {
        let side = u32::try_from(self.side)
            .map_err(|_| CodecError::new("the map image is too large"))?;
        return Ok(MapImage { width: side, height: side, rgba: self.rgba });
    }

    /// Decode one square texture into its cell. Transparent pixels show the
    /// black background.
    pub(crate) fn place<S: FileSource>(
        &mut self,
        reader: &mut ResourceReader<'_, S>,
        texture: &Texture,
        placement: &Placement,
    ) -> Result<(), CodecError>
    {
        let shape = StripShape::of(texture)?;
        let [shift_x, shift_y] = placement.shift;
        if !shape.width.is_multiple_of(self.reduction)
        {
            return Err(CodecError::new(format!(
                "texture `{}` is too small for the requested map size",
                texture.name
            )));
        }
        reader.skip_to(texture.data_offset)?;
        let mut packed = vec![0u8; shape.packed_bytes];
        let mut strip = vec![0u8; shape.row_bytes.saturating_mul(texture.format.strip_rows())];
        let blank = vec![0u8; shape.row_bytes];
        let mut shifted = blank.clone();
        let mut cell = CellRows::new(placement.origin, shape.width, self.reduction);
        for _ in 0..shift_y.max(0)
        {
            cell.add_row(self, &blank)?;
        }
        let mut dropped_rows = shift_y.min(0).unsigned_abs();
        for _ in 0..shape.strips
        {
            reader.read_exact(&mut packed)?;
            decode_strip(texture.format, &packed, &mut strip, shape.row_bytes);
            for row in strip.chunks_exact(shape.row_bytes)
            {
                if dropped_rows > 0
                {
                    dropped_rows = dropped_rows.saturating_sub(1);
                    continue;
                }
                cell.add_row(self, shifted_row(row, shift_x, &mut shifted))?;
            }
        }
        while !cell.is_full()
        {
            cell.add_row(self, &blank)?;
        }
        return Ok(());
    }

    /// The canvas pixels one map row of a texture lands on.
    fn row_mut(
        &mut self,
        map_row: usize,
        map_x: usize,
        map_width: usize,
    ) -> Result<&mut [u8], CodecError>
    {
        let reduced = |value: usize| value.checked_div(self.reduction).unwrap_or(0);
        let start = reduced(map_row)
            .saturating_mul(self.side)
            .saturating_add(reduced(map_x))
            .saturating_mul(RGBA_BYTES);
        let length = reduced(map_width).saturating_mul(RGBA_BYTES);
        return self
            .rgba
            .get_mut(start..start.saturating_add(length))
            .ok_or_else(|| CodecError::new("a texture lies outside the map"));
    }
}

/// One texture of any size as a picture of its own, with its alpha. The reader
/// must not be past its pixels yet.
pub(crate) fn read_picture<S: FileSource>(reader: &mut ResourceReader<'_, S>, texture: &Texture) -> Result<MapImage, CodecError>
{
    let shape = StripShape::of_any(texture)?;
    let strip_rows = texture.format.strip_rows();
    let strip_bytes = shape.row_bytes.saturating_mul(strip_rows);
    let mut packed = vec![0u8; shape.packed_bytes];
    let mut rgba = vec![0u8; strip_bytes.saturating_mul(shape.strips)];
    reader.skip_to(texture.data_offset)?;
    for strip in rgba.chunks_exact_mut(strip_bytes)
    {
        reader.read_exact(&mut packed)?;
        decode_strip(texture.format, &packed, strip, shape.row_bytes);
    }
    return Ok(MapImage { width: texture.width, height: texture.height, rgba });
}

/// Byte counts for reading one texture strip by strip.
struct StripShape
{
    width: usize,
    row_bytes: usize,
    packed_bytes: usize,
    strips: usize,
}

impl StripShape
{
    /// Of a texture that is a part of the map.
    fn of(texture: &Texture) -> Result<Self, CodecError>
    {
        if texture.width != texture.height
        {
            return Err(CodecError::new(format!(
                "texture `{}` is {}x{}, not a square",
                texture.name, texture.width, texture.height
            )));
        }
        return Self::of_any(texture);
    }

    fn of_any(texture: &Texture) -> Result<Self, CodecError>
    {
        let width = to_usize(texture.width)?;
        let height = to_usize(texture.height)?;
        let rows = texture.format.strip_rows();
        if width == 0 || height == 0 || !width.is_multiple_of(BLOCK_SIDE) || !height.is_multiple_of(rows)
        {
            return Err(CodecError::new(format!(
                "texture `{}` is {width}x{height}, not made of whole blocks",
                texture.name
            )));
        }
        let packed_bytes = match texture.format
        {
            PixelFormat::Dxt1 | PixelFormat::Dxt3 | PixelFormat::Dxt5 => width
                .div_ceil(BLOCK_SIDE)
                .saturating_mul(texture.format.block_bytes()),
            PixelFormat::A8R8G8B8 => to_usize(texture.stride)?,
        };
        let row_bytes = width.saturating_mul(RGBA_BYTES);
        if texture.format == PixelFormat::A8R8G8B8 && packed_bytes < row_bytes
        {
            return Err(CodecError::new(format!(
                "texture `{}` has a {packed_bytes}-byte row for {width} pixels",
                texture.name
            )));
        }
        return Ok(Self {
            width,
            row_bytes,
            packed_bytes,
            strips: height.div_ceil(rows),
        });
    }
}

/// Fills one texture's cell of the canvas from the top.
struct CellRows
{
    origin_x: usize,
    width: usize,
    next_row: usize,
    end_row: usize,
    reducer: RowReducer,
}

impl CellRows
{
    fn new([origin_x, origin_y]: [usize; 2], side: usize, reduction: usize) -> Self
    {
        return Self {
            origin_x,
            width: side,
            next_row: origin_y,
            end_row: origin_y.saturating_add(side),
            reducer: RowReducer::new(side, reduction),
        };
    }

    fn is_full(&self) -> bool
    {
        return self.next_row >= self.end_row;
    }

    /// Add the next row. Rows below the cell are dropped.
    fn add_row(&mut self, canvas: &mut MapCanvas, row: &[u8]) -> Result<(), CodecError>
    {
        if self.is_full()
        {
            return Ok(());
        }
        let target = canvas.row_mut(self.next_row, self.origin_x, self.width)?;
        self.reducer.add_row(row, target);
        self.next_row = self.next_row.saturating_add(1);
        return Ok(());
    }
}

/// `row` moved `shift` pixels to the right, built in `shifted`. The free end
/// is transparent.
fn shifted_row<'a>(row: &'a [u8], shift: isize, shifted: &'a mut [u8]) -> &'a [u8]
{
    if shift == 0
    {
        return row;
    }
    let distance = shift.unsigned_abs().saturating_mul(RGBA_BYTES).min(row.len());
    let kept = row.len().saturating_sub(distance);
    let (from, to) = if shift > 0 { (0, distance) } else { (distance, 0) };
    shifted.fill(0);
    if let (Some(source), Some(target)) = (
        row.get(from..from.saturating_add(kept)),
        shifted.get_mut(to..to.saturating_add(kept)),
    )
    {
        target.copy_from_slice(source);
    }
    return shifted;
}

/// Averages `reduction` rows and columns of opaque pixels into one canvas row.
struct RowReducer
{
    reduction: usize,
    rows_added: usize,
    /// The alpha-weighted color sums of each canvas pixel.
    sums: Vec<[u32; 3]>,
}

impl RowReducer
{
    fn new(width: usize, reduction: usize) -> Self
    {
        let columns = width.checked_div(reduction).unwrap_or(0);
        let sums = if reduction > 1 { vec![[0u32; 3]; columns] } else { Vec::new() };
        return Self { reduction, rows_added: 0, sums };
    }

    /// Add one row; `target` is written once `reduction` rows are in.
    fn add_row(&mut self, row: &[u8], target: &mut [u8])
    {
        if self.reduction <= 1
        {
            for (pixel, slot) in row
                .chunks_exact(RGBA_BYTES)
                .zip(target.chunks_exact_mut(RGBA_BYTES))
            {
                slot.copy_from_slice(&over_black(pixel));
            }
            return;
        }
        let group_bytes = self.reduction.saturating_mul(RGBA_BYTES);
        for (group, sum) in row.chunks_exact(group_bytes).zip(self.sums.iter_mut())
        {
            for pixel in group.chunks_exact(RGBA_BYTES)
            {
                let [red, green, blue, _] = over_black(pixel);
                sum[0] = sum[0].wrapping_add(u32::from(red));
                sum[1] = sum[1].wrapping_add(u32::from(green));
                sum[2] = sum[2].wrapping_add(u32::from(blue));
            }
        }
        self.rows_added = self.rows_added.saturating_add(1);
        if self.rows_added < self.reduction
        {
            return;
        }
        self.rows_added = 0;
        let pixels = self.reduction.saturating_mul(self.reduction);
        let count = u32::try_from(pixels).unwrap_or(u32::MAX).max(1);
        for (sum, slot) in self
            .sums
            .iter_mut()
            .zip(target.chunks_exact_mut(RGBA_BYTES))
        {
            let mean = |total: u32| low_byte(total.checked_div(count).unwrap_or(0));
            slot.copy_from_slice(&[mean(sum[0]), mean(sum[1]), mean(sum[2]), 255]);
            *sum = [0; 3];
        }
    }
}

/// One RGBA pixel drawn over black.
fn over_black(pixel: &[u8]) -> [u8; RGBA_BYTES]
{
    let &[red, green, blue, alpha] = pixel else
    {
        return BLACK;
    };
    if alpha == 255
    {
        return [red, green, blue, 255];
    }
    let scale = |channel: u8| {
        return low_byte(u32::from(channel).wrapping_mul(u32::from(alpha)).div_euclid(255));
    };
    return [scale(red), scale(green), scale(blue), 255];
}

/// Decode one strip of stored rows into RGBA rows.
fn decode_strip(format: PixelFormat, packed: &[u8], strip: &mut [u8], row_bytes: usize)
{
    if format == PixelFormat::A8R8G8B8
    {
        for (stored, slot) in packed
            .chunks_exact(RGBA_BYTES)
            .zip(strip.chunks_exact_mut(RGBA_BYTES))
        {
            if let &[blue, green, red, alpha] = stored
            {
                slot.copy_from_slice(&[red, green, blue, alpha]);
            }
        }
        return;
    }
    let mut rows = strip.chunks_exact_mut(row_bytes);
    let (Some(first), Some(second), Some(third), Some(fourth)) =
        (rows.next(), rows.next(), rows.next(), rows.next())
    else
    {
        return;
    };
    let targets = first
        .chunks_exact_mut(BLOCK_ROW_BYTES)
        .zip(second.chunks_exact_mut(BLOCK_ROW_BYTES))
        .zip(third.chunks_exact_mut(BLOCK_ROW_BYTES))
        .zip(fourth.chunks_exact_mut(BLOCK_ROW_BYTES));
    for (block, (((first, second), third), fourth)) in
        packed.chunks_exact(format.block_bytes()).zip(targets)
    {
        decode_block(format, block, [first, second, third, fourth]);
    }
}

/// Decode one 4x4 block into four rows of four pixels.
fn decode_block(format: PixelFormat, block: &[u8], rows: [&mut [u8]; BLOCK_SIDE])
{
    let color_offset = block.len().saturating_sub(8);
    let (alpha_part, color_part) = block.split_at(color_offset);
    let &[low0, high0, low1, high1, ref selectors @ ..] = color_part else
    {
        return;
    };
    let palette = color_palette(
        u16::from_le_bytes([low0, high0]),
        u16::from_le_bytes([low1, high1]),
        format == PixelFormat::Dxt1,
    );
    let mut alphas = block_alphas(format, alpha_part);
    for (row, selector) in rows.into_iter().zip(selectors)
    {
        let mut bits = *selector;
        for slot in row.chunks_exact_mut(RGBA_BYTES)
        {
            let color = match bits & 3
            {
                0 => palette[0],
                1 => palette[1],
                2 => palette[2],
                _ => palette[3],
            };
            slot.copy_from_slice(&color);
            bits >>= 2;
            if let (Some(alpha), Some(slot)) = (alphas.next_alpha(), slot.last_mut())
            {
                *slot = alpha;
            }
        }
    }
}

/// The separately stored alpha of a block's sixteen pixels, in pixel order.
enum BlockAlphas
{
    /// DXT1 keeps alpha in its color palette.
    InPalette,
    /// DXT3: four bits a pixel.
    Explicit(u64),
    /// DXT5: three-bit selectors into an eight-value ramp.
    Ramp([u8; 8], u64),
}

impl BlockAlphas
{
    fn next_alpha(&mut self) -> Option<u8>
    {
        return match self
        {
            Self::InPalette => None,
            Self::Explicit(bits) =>
            {
                let nibble = u8::try_from(*bits & 0xF).unwrap_or(0);
                *bits >>= 4;
                Some(nibble.wrapping_mul(0x11))
            }
            Self::Ramp(ramp, bits) =>
            {
                let selector = usize::try_from(*bits & 7).unwrap_or(0);
                *bits >>= 3;
                ramp.get(selector).copied()
            }
        };
    }
}

fn block_alphas(format: PixelFormat, stored: &[u8]) -> BlockAlphas
{
    let Ok(bytes) = <[u8; 8]>::try_from(stored) else
    {
        return BlockAlphas::InPalette;
    };
    let bits = u64::from_le_bytes(bytes);
    if format == PixelFormat::Dxt3
    {
        return BlockAlphas::Explicit(bits);
    }
    let [first, second, ..] = bytes;
    return BlockAlphas::Ramp(alpha_ramp(first, second), bits >> 16);
}

fn alpha_ramp(first: u8, second: u8) -> [u8; 8]
{
    let mut ramp = [first, second, 0, 0, 0, 0, 0, 255];
    let steps = if first > second { 7u32 } else { 5u32 };
    for (slot, weight) in ramp.iter_mut().skip(2).zip(1..steps)
    {
        *slot = mix(first, second, [steps.saturating_sub(weight), weight]);
    }
    return ramp;
}

/// The four colors of a block. Only DXT1 has the three-color form with a
/// transparent fourth entry.
fn color_palette(first: u16, second: u16, allow_transparent: bool) -> [[u8; RGBA_BYTES]; 4]
{
    let start = color_from_565(first);
    let end = color_from_565(second);
    let blend = |weights: [u32; 2]| {
        return [
            mix(start[0], end[0], weights),
            mix(start[1], end[1], weights),
            mix(start[2], end[2], weights),
            255,
        ];
    };
    if allow_transparent && first <= second
    {
        return [start, end, blend([1, 1]), [0; RGBA_BYTES]];
    }
    return [start, end, blend([2, 1]), blend([1, 2])];
}

/// `first` and `second` averaged by weight.
fn mix(first: u8, second: u8, weights: [u32; 2]) -> u8
{
    let [first_weight, second_weight] = weights;
    let sum = u32::from(first)
        .wrapping_mul(first_weight)
        .wrapping_add(u32::from(second).wrapping_mul(second_weight));
    return low_byte(sum.checked_div(first_weight.wrapping_add(second_weight)).unwrap_or(0));
}

fn color_from_565(color: u16) -> [u8; RGBA_BYTES]
{
    let widen = |value: u16, largest: u32| {
        return low_byte(u32::from(value).wrapping_mul(255).div_euclid(largest));
    };
    return [
        widen(color >> 11, 31),
        widen((color >> 5) & 0x3F, 63),
        widen(color & 0x1F, 31),
        255,
    ];
}

fn low_byte(value: u32) -> u8
{
    return u8::try_from(value).unwrap_or(255);
}
