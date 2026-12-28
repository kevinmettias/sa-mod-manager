//! The radar map: `radarNN.txd` tiles in `models/gta3.img`, each a RenderWare
//! texture dictionary holding one DXT1 texture. Format and measurements:
//! `docs/formats/gta-sa-radar-map.md`.

use crate::archive::{Entry, MAIN_ARCHIVE, ReadArchive, entries};
use crate::texture_dictionary::textures;
use crate::{CodecError, MapImage};

/// Largest tile file read; the game's own tiles are 10 KB.
const MAX_TILE_BYTES: usize = 32 * 1024 * 1024;

const RGBA_BYTES: usize = 4;

/// The radar tiles of one install, in tile order.
pub struct RadarMap<'a>
{
    read: ReadArchive<'a>,
    columns: usize,
    rows: usize,
    tiles: Vec<Entry>,
}

impl<'a> RadarMap<'a>
{
    /// Find the tiles of a `[columns, rows]` grid. `None` when the archive has
    /// no radar tile at all.
    pub fn open(read: ReadArchive<'a>, grid: [usize; 2]) -> Result<Option<Self>, CodecError>
    {
        let [columns, rows] = grid;
        let count = columns.saturating_mul(rows);
        if count == 0
        {
            return Err(CodecError::new("the radar tile grid is empty"));
        }
        let Some(tiles) = find_tiles(read, count)? else
        {
            return Ok(None);
        };
        return Ok(Some(Self {
            read,
            columns,
            rows,
            tiles,
        }));
    }

    /// The bytes of every tile file, in tile order. They identify the map:
    /// hashing the whole archive would read close to a gigabyte to learn about
    /// 1.4 MB.
    pub fn tile_files(&self) -> impl Iterator<Item = Result<Vec<u8>, CodecError>> + '_
    {
        return self.tiles.iter().map(|tile| return self.read_tile(tile));
    }

    /// The tiles joined into one picture: tile 0 at the top left, then row by
    /// row.
    pub fn image(&self) -> Result<MapImage, CodecError>
    {
        let mut canvas = Vec::new();
        let mut tile_size = (0u32, 0u32);
        for (number, tile) in self.tiles.iter().enumerate()
        {
            let (width, height, rgba) = self.decode_tile(tile)?;
            if number == 0
            {
                tile_size = (width, height);
                canvas = vec![0u8; canvas_bytes(tile_size, self.columns, self.rows)?];
            }
            if (width, height) != tile_size
            {
                return Err(CodecError::new(format!(
                    "radar tile `{}` is {width}x{height}, the first tile is {}x{}",
                    tile.name, tile_size.0, tile_size.1
                )));
            }
            place_tile(&mut canvas, &rgba, tile_size, self.columns, number).ok_or_else(|| {
                return CodecError::new(format!("radar tile `{}` lies outside the map", tile.name));
            })?;
        }
        let side = |tile_side: u32, count: usize| {
            return tile_side.saturating_mul(u32::try_from(count).unwrap_or(u32::MAX));
        };
        return Ok(MapImage {
            width: side(tile_size.0, self.columns),
            height: side(tile_size.1, self.rows),
            rgba: canvas,
        });
    }

    fn read_tile(&self, tile: &Entry) -> Result<Vec<u8>, CodecError>
    {
        if tile.length > MAX_TILE_BYTES
        {
            return Err(CodecError::new(format!(
                "radar tile `{}` is {} bytes",
                tile.name, tile.length
            )));
        }
        return (self.read)(tile.offset, tile.length).ok_or_else(|| {
            return CodecError::new(format!(
                "radar tile `{}` lies past the end of `{MAIN_ARCHIVE}`",
                tile.name
            ));
        });
    }

    fn decode_tile(&self, tile: &Entry) -> Result<(u32, u32, Vec<u8>), CodecError>
    {
        let bytes = self.read_tile(tile)?;
        let texture = textures(&bytes).and_then(|textures| return textures.into_iter().next()).ok_or_else(|| {
            return CodecError::new(format!("radar tile `{}` is not a Direct3D 9 texture", tile.name));
        })?;
        let picture = texture.picture().map_err(|reason| {
            return CodecError::new(format!("radar tile `{}`: {reason}", tile.name));
        })?;
        return Ok((picture.width, picture.height, picture.rgba));
    }
}

/// The tile number of `radarNN.txd`. The archive also holds models whose names
/// contain `radar`, such as `a51_radarroom.dff`.
fn tile_number(name: &str) -> Option<usize>
{
    let lower = name.to_ascii_lowercase();
    let digits = lower.strip_prefix("radar")?.strip_suffix(".txd")?;
    if digits.is_empty() || !digits.bytes().all(|byte| return byte.is_ascii_digit())
    {
        return None;
    }
    return digits.parse().ok();
}

/// The tiles `0..count` in tile order, or `None` when the archive has no radar
/// tiles at all.
fn find_tiles(read: ReadArchive<'_>, count: usize) -> Result<Option<Vec<Entry>>, CodecError>
{
    let files = entries(read, |name| return tile_number(name).is_some())?;
    let found = !files.is_empty();
    let mut tiles: Vec<Option<Entry>> = Vec::new();
    tiles.resize_with(count, || return None);
    for file in files
    {
        if let Some(slot) = tile_number(&file.name).and_then(|number| return tiles.get_mut(number))
        {
            *slot = Some(file);
        }
    }
    if !found
    {
        return Ok(None);
    }
    return tiles
        .into_iter()
        .enumerate()
        .map(|(number, tile)| {
            return tile.ok_or_else(|| {
                return CodecError::new(format!(
                    "`{MAIN_ARCHIVE}` has no radar tile `radar{number:02}.txd`"
                ));
            });
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some);
}

fn canvas_bytes(tile_size: (u32, u32), columns: usize, rows: usize) -> Result<usize, CodecError>
{
    let (width, height) = tile_size;
    return usize::try_from(width)
        .ok()
        .and_then(|width| return width.checked_mul(columns))
        .and_then(|width| return width.checked_mul(rows))
        .and_then(|pixels| return pixels.checked_mul(usize::try_from(height).ok()?))
        .and_then(|pixels| return pixels.checked_mul(RGBA_BYTES))
        .filter(|bytes| return *bytes > 0)
        .ok_or_else(|| {
            return CodecError::new(format!("radar tiles of {width}x{height} make no map"));
        });
}

/// Copy one tile into its place on the canvas.
fn place_tile(
    canvas: &mut [u8],
    rgba: &[u8],
    tile_size: (u32, u32),
    columns: usize,
    number: usize,
) -> Option<()>
{
    let tile_row_bytes = usize::try_from(tile_size.0).ok()?.checked_mul(RGBA_BYTES)?;
    let tile_rows = usize::try_from(tile_size.1).ok()?;
    let canvas_row_bytes = tile_row_bytes.checked_mul(columns)?;
    let left = number.checked_rem(columns)?.checked_mul(tile_row_bytes)?;
    let top = number.checked_div(columns)?.checked_mul(tile_rows)?;
    for (row, pixels) in rgba.chunks_exact(tile_row_bytes).enumerate()
    {
        let start = top
            .checked_add(row)?
            .checked_mul(canvas_row_bytes)?
            .checked_add(left)?;
        canvas
            .get_mut(start..start.checked_add(tile_row_bytes)?)?
            .copy_from_slice(pixels);
    }
    return Some(());
}
