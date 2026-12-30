//! The GTA V world map, drawn from the radar tiles in the user's own install.
//!
//! The archive's index is encrypted, but the tiles themselves are not: each is
//! a texture dictionary stored as a plain deflate stream, 16 bytes into a
//! 512-byte block. The reader therefore walks the blocks, recognises the
//! streams and picks the tiles by the name each dictionary carries. No key is
//! needed. The format and its measurements are in `docs/formats/gta-v-save.md`.

mod drawables;
mod map_icons;
mod model_textures;
mod pixels;
mod placements;
mod resource;
mod roads;
mod vector_tiles;
mod world_build;
mod world_textures;

use std::ops::ControlFlow;

pub use self::drawables::{Drawable, DrawableCorner, DrawableMesh, DrawablePlace, drawable_in_resource, read_archive_drawable_places, read_archive_drawables, read_dictionary_drawable_places, read_dictionary_drawables, read_drawable, read_drawable_at};
pub use self::map_icons::{MapIcon, read_map_icons};
pub use self::model_textures::{best_texture, best_texture_for, best_texture_name, best_texture_name_for, mesh_texture_names_for, packed_texture, shape_of};
pub use self::placements::{Placement, read_placements};
pub use self::roads::read_roads;
pub use self::vector_tiles::{DRAWING_ARCHIVE, read_map_drawing};
pub use self::world_build::{BuiltWorld, build_world};
pub use self::world_textures::{ArchiveScan, BlockForm, TextureAt, WorldTexture, scan_archive, read_archive_texture_names, read_archive_textures, read_texture_dictionary, textures_in_dictionary_at};
use self::pixels::{RGBA_BYTES, decode_blocks};
use self::resource::{BLOCK_BYTES, TextureData, read_texture, starts_deflate_stream};
use crate::CodecError;

/// The archive that holds the radar tiles and the marks on them, from the game's
/// folder.
pub const MAP_ARCHIVE: &str = "x64b.rpf";

/// Tiles from west to east and from north to south.
const COLUMNS: usize = 2;
const ROWS: usize = 3;
const TILES: usize = 6;
const DETAIL_PREFIX: &str = "minimap_sea_";
const BASE_PREFIX: &str = "minimap_";
/// How much of the archive one scan step holds.
const SCAN_BYTES: usize = 1024 * 1024;

/// A decoded, fully opaque RGBA map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The archive as the caller lets the codec read it.
pub(crate) struct Archive<'a>
{
    name: &'static str,
    size: u64,
    read: &'a mut dyn FnMut(u64, usize) -> Option<Vec<u8>>,
}

impl Archive<'_>
{
    /// Up to `length` bytes at `offset`, fewer at the end of the archive.
    fn read_up_to(&mut self, offset: u64, length: usize) -> Result<Vec<u8>, CodecError>
    {
        let left = usize::try_from(self.size.saturating_sub(offset)).unwrap_or(usize::MAX);
        return (self.read)(offset, length.min(left)).ok_or_else(|| {
            return CodecError::usage(format!("could not read `{}` at {offset:#x}", self.name));
        });
    }

    /// Show `visit` where each resource starts, until it has what it looks for.
    fn visit_resources(
        &mut self,
        visit: &mut dyn FnMut(&mut Self, u64) -> Result<ControlFlow<()>, CodecError>,
    ) -> Result<(), CodecError>
    {
        let mut offset = 0u64;
        while offset < self.size
        {
            let chunk = self.read_up_to(offset, SCAN_BYTES)?;
            let mut block_at = offset;
            for block in chunk.chunks(BLOCK_BYTES)
            {
                if starts_deflate_stream(block) && visit(self, block_at)?.is_break()
                {
                    return Ok(());
                }
                block_at = block_at.saturating_add(BLOCK_BYTES as u64);
            }
            offset = offset.saturating_add(SCAN_BYTES as u64);
        }
        return Ok(());
    }
}

/// One layer of the map: its tiles in row order.
#[derive(Default)]
struct Layer
{
    tiles: [Option<TextureData>; TILES],
}

impl Layer
{
    fn is_complete(&self) -> bool
    {
        return self.tiles.iter().all(Option::is_some);
    }

    fn is_empty(&self) -> bool
    {
        return self.tiles.iter().all(Option::is_none);
    }
}

/// Draw the map. `read` returns the asked bytes of [`MAP_ARCHIVE`], which is
/// `archive_size` bytes long.
///
/// The base tiles cover the whole map and are opaque. The detail tiles have
/// twice their resolution and are transparent over the open sea, so they are
/// drawn over the base.
///
/// # Errors
///
/// When the archive cannot be read, or holds no complete set of base tiles in
/// the texture layout of GTA V Enhanced or of the older GTA V.
pub fn read_map_image(
    archive_size: u64,
    read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<MapImage, CodecError>
{
    let mut archive = Archive {
        name: MAP_ARCHIVE,
        size: archive_size,
        read,
    };
    let (base, detail) = find_layers(&mut archive)?;
    if base.is_empty()
    {
        return Err(CodecError::usage(format!(
            "`{MAP_ARCHIVE}` holds no map tiles in a texture layout of GTA V"
        )));
    }
    let base = draw_layer(&base, BASE_PREFIX)?;
    if detail.is_empty()
    {
        return Ok(base);
    }
    return blend(&base, draw_layer(&detail, DETAIL_PREFIX)?);
}

/// Walk the archive until both layers are complete.
fn find_layers(archive: &mut Archive<'_>) -> Result<(Layer, Layer), CodecError>
{
    let mut base = Layer::default();
    let mut detail = Layer::default();
    archive.visit_resources(&mut |archive, block_at| {
        read_tile(archive, block_at, &mut base, &mut detail)?;
        let is_done = base.is_complete() && detail.is_complete();
        return Ok(if is_done { ControlFlow::Break(()) } else { ControlFlow::Continue(()) });
    })?;
    return Ok((base, detail));
}

fn read_tile(
    archive: &mut Archive<'_>,
    block_at: u64,
    base: &mut Layer,
    detail: &mut Layer,
) -> Result<(), CodecError>
{
    let mut place = None;
    let texture = read_texture(archive, block_at, &mut |name| {
        place = tile_index(name, DETAIL_PREFIX)
            .map(|index| return (true, index))
            .or_else(|| return tile_index(name, BASE_PREFIX).map(|index| return (false, index)));
        return place.is_some();
    })?;
    if let Some((is_detail, index)) = place
    {
        let layer = if is_detail { detail } else { base };
        if let Some(tile) = layer.tiles.get_mut(index)
            && tile.is_none()
        {
            *tile = texture;
        }
    }
    return Ok(());
}

/// The place of `<prefix><row>_<column>` in row order.
fn tile_index(name: &str, prefix: &str) -> Option<usize>
{
    let (row, column) = name.strip_prefix(prefix)?.split_once('_')?;
    let row: usize = row.parse().ok()?;
    let column: usize = column.parse().ok()?;
    if row >= ROWS || column >= COLUMNS
    {
        return None;
    }
    return row.checked_mul(COLUMNS)?.checked_add(column);
}

/// Put a layer's tiles side by side.
fn draw_layer(layer: &Layer, prefix: &str) -> Result<MapImage, CodecError>
{
    let mut sheet: Option<Sheet> = None;
    for (index, tile) in layer.tiles.iter().enumerate()
    {
        let row = index.checked_div(COLUMNS).unwrap_or(0);
        let column = index.checked_rem(COLUMNS).unwrap_or(0);
        let refusal = |reason: &str| {
            return CodecError::usage(format!("map tile `{prefix}{row}_{column}` {reason}"));
        };
        let tile = tile.as_ref().ok_or_else(|| {
            return refusal(&format!("is not in `{MAP_ARCHIVE}`"));
        })?;
        let pixels = decode_blocks(tile).ok_or_else(|| return refusal("is cut short"))?;
        let sheet = sheet.get_or_insert_with(|| return Sheet::new(tile.width, tile.height));
        sheet
            .place(tile, &pixels, row, column)
            .ok_or_else(|| return refusal("does not have the size of the other tiles"))?;
    }
    return sheet
        .and_then(Sheet::into_image)
        .ok_or_else(|| return CodecError::usage("the map is too large".to_string()));
}

/// The picture a layer is drawn on.
struct Sheet
{
    tile_width: usize,
    tile_height: usize,
    rgba: Vec<u8>,
}

impl Sheet
{
    fn new(tile_width: usize, tile_height: usize) -> Self
    {
        let bytes = tile_width
            .saturating_mul(tile_height)
            .saturating_mul(TILES)
            .saturating_mul(RGBA_BYTES);
        return Self {
            tile_width,
            tile_height,
            rgba: vec![0; bytes],
        };
    }

    fn row_bytes(&self) -> usize
    {
        return self.tile_width.saturating_mul(COLUMNS).saturating_mul(RGBA_BYTES);
    }

    fn place(&mut self, tile: &TextureData, pixels: &[u8], row: usize, column: usize) -> Option<()>
    {
        if tile.width != self.tile_width || tile.height != self.tile_height
        {
            return None;
        }
        let tile_row_bytes = self.tile_width.checked_mul(RGBA_BYTES)?;
        let row_bytes = self.row_bytes();
        let left = column.checked_mul(tile_row_bytes)?;
        let top = row.checked_mul(self.tile_height)?;
        for (line, source) in pixels.chunks_exact(tile_row_bytes).enumerate()
        {
            let start = top.checked_add(line)?.checked_mul(row_bytes)?.checked_add(left)?;
            let target = self.rgba.get_mut(start..start.checked_add(tile_row_bytes)?)?;
            target.copy_from_slice(source);
        }
        return Some(());
    }

    fn into_image(self) -> Option<MapImage>
    {
        return Some(MapImage {
            width: u32::try_from(self.tile_width.checked_mul(COLUMNS)?).ok()?,
            height: u32::try_from(self.tile_height.checked_mul(ROWS)?).ok()?,
            rgba: self.rgba,
        });
    }
}

/// Draw `detail` over `base`, which is stretched to the same size.
fn blend(base: &MapImage, mut detail: MapImage) -> Result<MapImage, CodecError>
{
    let base_width = usize::try_from(base.width).unwrap_or(0);
    let row_bytes = usize::try_from(detail.width).unwrap_or(0).saturating_mul(RGBA_BYTES);
    let across = detail.width.checked_div(base.width).unwrap_or(0);
    let down = detail.height.checked_div(base.height).unwrap_or(0);
    if across == 0
        || down == 0
        || base.width.checked_mul(across) != Some(detail.width)
        || base.height.checked_mul(down) != Some(detail.height)
    {
        return Err(CodecError::usage(format!(
            "the map's detail tiles make {}x{} pixels, which is not a multiple of its base \
             tiles' {}x{}",
            detail.width, detail.height, base.width, base.height
        )));
    }
    let across = usize::try_from(across).unwrap_or(1);
    let down = usize::try_from(down).unwrap_or(1);
    for (y, line) in detail.rgba.chunks_exact_mut(row_bytes).enumerate()
    {
        let base_start = y
            .checked_div(down)
            .unwrap_or(0)
            .saturating_mul(base_width)
            .saturating_mul(RGBA_BYTES);
        let base_line = base.rgba.get(base_start..).unwrap_or(&[]);
        let base_pixels = base_line.as_chunks::<RGBA_BYTES>().0;
        let groups = line.chunks_mut(across.saturating_mul(RGBA_BYTES));
        for (under, group) in base_pixels.iter().zip(groups)
        {
            for over in group.as_chunks_mut::<RGBA_BYTES>().0
            {
                *over = blend_pixel(*under, *over);
            }
        }
    }
    return Ok(detail);
}

fn blend_pixel(under: [u8; RGBA_BYTES], over: [u8; RGBA_BYTES]) -> [u8; RGBA_BYTES]
{
    let [under_red, under_green, under_blue, _] = under;
    let [red, green, blue, alpha] = over;
    let mix = |over: u8, under: u8| -> u8
    {
        let opaque = u32::from(over).saturating_mul(u32::from(alpha));
        let through = u32::from(u8::MAX).saturating_sub(u32::from(alpha));
        let sum = opaque.saturating_add(u32::from(under).saturating_mul(through));
        let rounded = sum.saturating_add(127).checked_div(255).unwrap_or(0);
        return u8::try_from(rounded).unwrap_or(u8::MAX);
    };
    return [
        mix(red, under_red),
        mix(green, under_green),
        mix(blue, under_blue),
        u8::MAX,
    ];
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
