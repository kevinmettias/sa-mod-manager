//! The radar map: `radarNN.txd` tiles in `models/gta3.img`, each a RenderWare
//! texture dictionary holding one DXT1 texture. Format and measurements:
//! `docs/formats/gta-sa-radar-map.md`.

use sa_mod_manager_volition_codecs::volition_texture::decode_dxt1;

use crate::{CodecError, MapImage, read_u16, read_u32};

/// The archive that holds the radar tiles, from the game's folder.
pub const RADAR_ARCHIVE: &str = "models/gta3.img";

const HEADER_BYTES: usize = 8;
const ENTRY_BYTES: usize = 32;
const NAME_OFFSET: usize = 8;
const SECTOR_BYTES: usize = 2048;
const MAX_DIRECTORY_BYTES: usize = 64 * 1024 * 1024;
/// Largest tile file read; the game's own tiles are 10 KB.
const MAX_TILE_BYTES: usize = 32 * 1024 * 1024;

const RW_STRUCT: u32 = 0x01;
const RW_TEXTURE_NATIVE: u32 = 0x15;
const RW_TEXTURE_DICTIONARY: u32 = 0x16;
const RW_HEADER_BYTES: usize = 12;
/// Offsets in a Direct3D 9 native texture's structure.
const FORMAT_OFFSET: usize = 76;
const WIDTH_OFFSET: usize = 80;
const HEIGHT_OFFSET: usize = 82;
const DATA_SIZE_OFFSET: usize = 88;
const DATA_OFFSET: usize = 92;
const PLATFORM_D3D9: u32 = 9;
const RGBA_BYTES: usize = 4;

/// Reads exactly the asked bytes of [`RADAR_ARCHIVE`]; `None` when they are not
/// there.
type ReadArchive<'a> = &'a dyn Fn(u64, usize) -> Option<Vec<u8>>;

/// Where one radar tile lies in the archive.
struct RadarTile
{
    name: String,
    offset: u64,
    length: usize,
}

/// The radar tiles of one install, in tile order.
pub struct RadarMap<'a>
{
    read: ReadArchive<'a>,
    columns: usize,
    rows: usize,
    tiles: Vec<RadarTile>,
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

    fn read_tile(&self, tile: &RadarTile) -> Result<Vec<u8>, CodecError>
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
                "radar tile `{}` lies past the end of `{RADAR_ARCHIVE}`",
                tile.name
            ));
        });
    }

    fn decode_tile(&self, tile: &RadarTile) -> Result<(u32, u32, Vec<u8>), CodecError>
    {
        let bytes = self.read_tile(tile)?;
        let (width, height, pixels) = first_texture(&bytes).ok_or_else(|| {
            return CodecError::new(format!(
                "radar tile `{}` is not a Direct3D 9 DXT1 texture",
                tile.name
            ));
        })?;
        let rgba = decode_dxt1(pixels, width, height).map_err(|reason| {
            return CodecError::new(format!("radar tile `{}`: {reason}", tile.name));
        })?;
        return Ok((width, height, rgba));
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
fn find_tiles(read: ReadArchive<'_>, count: usize) -> Result<Option<Vec<RadarTile>>, CodecError>
{
    let header = read(0, HEADER_BYTES)
        .ok_or_else(|| return CodecError::new(format!("`{RADAR_ARCHIVE}` has no header")))?;
    if header.get(..4) != Some(b"VER2".as_slice())
    {
        return Err(CodecError::new(format!("`{RADAR_ARCHIVE}` is not a VER2 archive")));
    }
    let directory_bytes = read_u32(&header, 4)
        .and_then(|entries| return usize::try_from(entries).ok())
        .and_then(|entries| return entries.checked_mul(ENTRY_BYTES))
        .filter(|bytes| return *bytes <= MAX_DIRECTORY_BYTES)
        .ok_or_else(|| {
            return CodecError::new(format!("`{RADAR_ARCHIVE}` has an oversized directory"));
        })?;
    let directory = read(HEADER_BYTES as u64, directory_bytes).ok_or_else(|| {
        return CodecError::new(format!("the directory of `{RADAR_ARCHIVE}` is cut short"));
    })?;
    let mut tiles: Vec<Option<RadarTile>> = Vec::new();
    tiles.resize_with(count, || return None);
    let mut found = false;
    for record in directory.as_chunks::<ENTRY_BYTES>().0
    {
        let name_bytes = record.get(NAME_OFFSET..).unwrap_or(&[]);
        let name = name_bytes.split(|byte| return *byte == 0).next().unwrap_or(&[]);
        let name = String::from_utf8_lossy(name);
        let Some(number) = tile_number(&name) else
        {
            continue;
        };
        found = true;
        if let Some(slot) = tiles.get_mut(number)
        {
            *slot = Some(RadarTile {
                name: name.into_owned(),
                offset: u64::from(read_u32(record, 0).unwrap_or(0))
                    .saturating_mul(SECTOR_BYTES as u64),
                length: usize::from(read_u16(record, 4).unwrap_or(0))
                    .saturating_mul(SECTOR_BYTES),
            });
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
                    "`{RADAR_ARCHIVE}` has no radar tile `radar{number:02}.txd`"
                ));
            });
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some);
}

/// Body of the RenderWare section at `offset` when it has the expected type.
fn section_body(bytes: &[u8], offset: usize, expected: u32) -> Option<(usize, usize)>
{
    if read_u32(bytes, offset)? != expected
    {
        return None;
    }
    let length = usize::try_from(read_u32(bytes, offset.checked_add(4)?)?).ok()?;
    return Some((offset.checked_add(RW_HEADER_BYTES)?, length));
}

/// Width, height and the DXT1 data of the first mip level of the first texture
/// in a texture dictionary.
fn first_texture(bytes: &[u8]) -> Option<(u32, u32, &[u8])>
{
    let (dictionary, _) = section_body(bytes, 0, RW_TEXTURE_DICTIONARY)?;
    let (count_body, count_length) = section_body(bytes, dictionary, RW_STRUCT)?;
    if read_u16(bytes, count_body)? == 0
    {
        return None;
    }
    let native = count_body.checked_add(count_length)?;
    let (native_body, _) = section_body(bytes, native, RW_TEXTURE_NATIVE)?;
    let (texture, texture_length) = section_body(bytes, native_body, RW_STRUCT)?;
    let end = texture.checked_add(texture_length)?;
    let texture = bytes.get(texture..end)?;
    if read_u32(texture, 0)? != PLATFORM_D3D9
        || texture.get(FORMAT_OFFSET..WIDTH_OFFSET)? != b"DXT1"
    {
        return None;
    }
    let width = u32::from(read_u16(texture, WIDTH_OFFSET)?);
    let height = u32::from(read_u16(texture, HEIGHT_OFFSET)?);
    let length = usize::try_from(read_u32(texture, DATA_SIZE_OFFSET)?).ok()?;
    let pixels = texture.get(DATA_OFFSET..DATA_OFFSET.checked_add(length)?)?;
    return Some((width, height, pixels));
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
