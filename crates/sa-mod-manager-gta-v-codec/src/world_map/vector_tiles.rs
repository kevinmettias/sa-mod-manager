//! The map as shapes. Close by, the game does not draw its radar from the tiles of
//! pixels but from meshes: triangles in the coordinates of the world, with a colour
//! at each corner and a height that says what lies over what. They are in drawable
//! dictionaries, which start as the radar's textures do, and both the older and the
//! newer game have the same ones. The format is in `docs/formats/gta-v-save.md`.

use std::ops::ControlFlow;

use miniz_oxide::inflate::decompress_to_vec_with_limit;
use sa_mod_manager_map_drawing::{Corner, MapDrawing};

use super::Archive;
use super::resource::{RESOURCE_HEADER, inflate_prefix, system_offset};
use crate::{CodecError, read_u16_le, read_u32_le};

/// The archive that holds the meshes, from the game's folder.
pub const DRAWING_ARCHIVE: &str = "x64e.rpf";

const TILE_PREFIX: &[u8] = b"minimap_";
/// The meshes are among the first files of the archive. This far from its start, or
/// from the last one that was found, there are no more.
const MOST_BETWEEN: u64 = 4 * 1024 * 1024;
/// The largest mesh of the game takes 184 KB, and 77 KB packed.
const MAX_TILE_BYTES: usize = 1024 * 1024;
const MAX_PACKED_BYTES: usize = 512 * 1024;
/// Enough to tell a dictionary from other data, packed and inflated.
const HEAD_INPUT: usize = 512;
const HEAD_BYTES: usize = 0x40;

/// Offsets in a dictionary: the hashes of its names, how many there are, and the
/// list of the drawables. A list is a pointer with a count after it.
const HASHES: usize = 0x20;
const HASH_COUNT: usize = 0x28;
const DRAWABLES: usize = 0x30;
/// Offsets in a drawable, a model and a geometry of either game.
const MODELS: usize = 0x50;
const DRAWABLE_NAME: usize = 0xa8;
const GEOMETRIES: usize = 0x08;
const INDEX_BUFFER: usize = 0x38;
const INDEX_COUNT: usize = 0x58;
const CORNER_COUNT: usize = 0x60;
const CORNER_STRIDE: usize = 0x70;
const CORNER_DATA: usize = 0x78;
/// Where an index buffer has its indices, in the older and in the newer game.
const INDEX_DATA: [usize; 2] = [0x10, 0x18];

const LIST_COUNT: usize = 0x08;
const LIST_ENTRY: usize = 8;
/// Three numbers for the place and four bytes for the colour.
const CORNER_BYTES: usize = 16;
const TRIANGLE_BYTES: usize = 6;

/// The triangles found so far, and the height of each corner.
#[derive(Default)]
struct Shapes
{
    corners: Vec<Corner>,
    heights: Vec<f32>,
    triangles: Vec<[u32; 3]>,
}

/// Read the map as shapes, in the coordinates of the world. `read` returns the asked
/// bytes of [`DRAWING_ARCHIVE`], which is `archive_size` bytes long.
///
/// # Errors
///
/// When the archive cannot be read, has none of the meshes near its start, or has one
/// that names corners it does not have.
pub fn read_map_drawing(
    archive_size: u64,
    read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>,
) -> Result<MapDrawing, CodecError>
{
    let mut archive = Archive { name: DRAWING_ARCHIVE, size: archive_size, read };
    let mut shapes = Shapes::default();
    let mut last_at = 0u64;
    archive.visit_resources(&mut |archive, block_at| {
        if block_at.saturating_sub(last_at) > MOST_BETWEEN
        {
            return Ok(ControlFlow::Break(()));
        }
        let Some(system) = read_dictionary(archive, block_at)? else
        {
            return Ok(ControlFlow::Continue(()));
        };
        for tile in list(&system, DRAWABLES).unwrap_or_default().into_iter().filter(|tile| return is_map_tile(&system, *tile))
        {
            shapes.add(&system, tile).ok_or_else(|| {
                return CodecError::usage(format!("a map mesh in `{DRAWING_ARCHIVE}` at {block_at:#x} is not as the game has them"));
            })?;
            last_at = block_at;
        }
        return Ok(ControlFlow::Continue(()));
    })?;
    if shapes.triangles.is_empty()
    {
        return Err(CodecError::usage(format!("`{DRAWING_ARCHIVE}` has no map meshes where the game keeps them")));
    }
    return Ok(shapes.into_drawing());
}

/// A dictionary of drawables at `block_at`; none for other data.
fn read_dictionary(archive: &mut Archive<'_>, block_at: u64) -> Result<Option<Vec<u8>>, CodecError>
{
    let stream_at = block_at.saturating_add(RESOURCE_HEADER as u64);
    let head = inflate_prefix(&archive.read_up_to(stream_at, HEAD_INPUT)?, HEAD_BYTES);
    let count = read_u16_le(&head, HASH_COUNT).filter(|count| return *count > 0);
    let is_dictionary = system_offset(&head, HASHES).is_some()
        && system_offset(&head, DRAWABLES).is_some()
        && count.is_some()
        && read_u16_le(&head, DRAWABLES.saturating_add(LIST_COUNT)) == count;
    if !is_dictionary
    {
        return Ok(None);
    }
    let packed = archive.read_up_to(stream_at, MAX_PACKED_BYTES)?;
    // What does not fit is a dictionary of something larger.
    return Ok(decompress_to_vec_with_limit(&packed, MAX_TILE_BYTES).ok());
}

fn is_map_tile(system: &[u8], drawable: usize) -> bool
{
    let name = drawable.checked_add(DRAWABLE_NAME).and_then(|at| return system_offset(system, at));
    return name.and_then(|at| return system.get(at..)).is_some_and(|name| return name.starts_with(TILE_PREFIX));
}

/// The places that a list leads to.
fn list(system: &[u8], at: usize) -> Option<Vec<usize>>
{
    let first = system_offset(system, at)?;
    let count = usize::from(read_u16_le(system, at.checked_add(LIST_COUNT)?)?);
    return (0..count).map(|index| return system_offset(system, first.checked_add(index.checked_mul(LIST_ENTRY)?)?)).collect();
}

impl Shapes
{
    /// Add what one drawable shows; none when it is not built as those of the map are.
    fn add(&mut self, system: &[u8], drawable: usize) -> Option<()>
    {
        for model in list(system, system_offset(system, drawable.checked_add(MODELS)?)?)?
        {
            for geometry in list(system, model.checked_add(GEOMETRIES)?)?
            {
                self.add_geometry(system, geometry)?;
            }
        }
        return Some(());
    }

    fn add_geometry(&mut self, system: &[u8], geometry: usize) -> Option<()>
    {
        let field = |offset: usize| return geometry.checked_add(offset);
        if usize::from(read_u16_le(system, field(CORNER_STRIDE)?)?) != CORNER_BYTES
        {
            return None;
        }
        let first = u32::try_from(self.corners.len()).ok()?;
        let count = read_u16_le(system, field(CORNER_COUNT)?)?;
        let corners = part(system, system_offset(system, field(CORNER_DATA)?)?, usize::from(count).checked_mul(CORNER_BYTES)?)?;
        for corner in corners.chunks_exact(CORNER_BYTES)
        {
            let number = |at: usize| return read_u32_le(corner, at).map(f32::from_bits).filter(|number| return number.is_finite());
            let [red, green, blue, _] = read_u32_le(corner, 12)?.to_le_bytes();
            self.corners.push(Corner { place: [number(0)?, number(4)?], color: [red, green, blue] });
            self.heights.push(number(8)?);
        }
        let buffer = system_offset(system, field(INDEX_BUFFER)?)?;
        let data = INDEX_DATA.iter().find_map(|offset| return system_offset(system, buffer.checked_add(*offset)?))?;
        let length = usize::try_from(read_u32_le(system, field(INDEX_COUNT)?)?).ok()?.checked_mul(2)?;
        for triangle in part(system, data, length)?.chunks_exact(TRIANGLE_BYTES)
        {
            let corner = |at: usize| {
                let index = read_u16_le(triangle, at).filter(|index| return *index < count)?;
                return first.checked_add(u32::from(index));
            };
            self.triangles.push([corner(0)?, corner(2)?, corner(4)?]);
        }
        return Some(());
    }

    /// The drawing, from what lies lowest to what lies highest. Triangles at the same
    /// height stay in the order of the game.
    fn into_drawing(self) -> MapDrawing
    {
        let height = |triangle: &[u32; 3]| -> f32 {
            let of = |corner: &u32| return usize::try_from(*corner).ok().and_then(|corner| return self.heights.get(corner)).copied().unwrap_or_default();
            return triangle.iter().map(of).sum();
        };
        let mut triangles = self.triangles;
        triangles.sort_by(|one, other| return height(one).total_cmp(&height(other)));
        return MapDrawing { corners: self.corners, triangles };
    }
}

fn part(system: &[u8], at: usize, length: usize) -> Option<&[u8]>
{
    return system.get(at..at.checked_add(length)?);
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
