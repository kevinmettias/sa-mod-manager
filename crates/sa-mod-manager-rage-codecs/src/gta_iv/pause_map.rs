//! The pause map, stitched from the sharper of its two texture sets: the
//! close-zoom tiles in `radar.img`, or the four quarters in
//! `frontend_360.wtd`.

use crate::archive_cipher::ArchiveCipher;
use crate::image_archive::{EntryRange, ImageArchive};
use crate::resource::ResourceReader;
use crate::texture_dictionary::{Texture, read_textures};
use crate::texture_pixels::{MapCanvas, Placement};
use crate::{CodecError, FileSource, MapImage, to_usize};

use super::{cipher, effective_path};

const TILE_ARCHIVE: &str = "pc/models/cdimages/radar.img";
const QUARTER_DICTIONARY: &str = "pc/textures/frontend_360.wtd";
/// The close-zoom tiles cover the world in a grid this wide and high, numbered
/// from the north-west corner row by row. Cells of open sea have no tile.
const GRID_SIDE: u32 = 12;
/// `map1` to `map4`: north-west, north-east, south-west, south-east.
const QUARTERS: [(&str, [u32; 2]); 4] =
    [("map1", [0, 0]), ("map2", [1, 0]), ("map3", [0, 1]), ("map4", [1, 1])];

/// The stored quarters are cut too far out: each lacks this share of its side
/// at the outer edge and ends in as many black pixels at the middle of the map
/// (2.5 pixels of 512). Moved inwards they meet and match the close-zoom tiles.
const QUARTER_SHIFT: [u32; 2] = [5, 1024];

/// One square texture and its place in the map.
struct Piece
{
    range: EntryRange,
    texture: Texture,
    cell: [u32; 2],
    /// The picture's move inside its cell, in pixels to the right and down.
    shift: [isize; 2],
}

/// The map textures chosen from one install.
pub struct PauseMap
{
    path: String,
    piece_side: u32,
    side: u32,
    pieces: Vec<Piece>,
    skipped: Option<CodecError>,
}

impl PauseMap
{
    /// Choose the sharper texture set of the install's effective files. `None`
    /// when the install has neither set.
    pub fn open<S: FileSource>(source: &S) -> Result<Option<Self>, CodecError>
    {
        return Self::open_with(source, || cipher(source));
    }

    pub(super) fn open_with<S, F>(source: &S, cipher: F) -> Result<Option<Self>, CodecError>
    where
        S: FileSource,
        F: FnOnce() -> Result<ArchiveCipher, CodecError>,
    {
        let tiles =
            effective_path(source, TILE_ARCHIVE)?.map(|path| tile_map(source, path, cipher));
        let quarters =
            effective_path(source, QUARTER_DICTIONARY)?.map(|path| quarter_map(source, path));
        return match (tiles, quarters)
        {
            (None, None) => Ok(None),
            (Some(Ok(tiles)), Some(Ok(quarters))) if quarters.side > tiles.side =>
            {
                Ok(Some(quarters))
            }
            (Some(Ok(tiles)), _) => Ok(Some(tiles)),
            (Some(Err(skipped)), Some(Ok(quarters))) =>
            {
                Ok(Some(Self { skipped: Some(skipped), ..quarters }))
            }
            (None, Some(quarters)) => quarters.map(Some),
            (Some(Err(tiles)), None) => Err(tiles),
            (Some(Err(tiles)), Some(Err(quarters))) =>
            {
                Err(CodecError::new(format!("{tiles}; {quarters}")))
            }
        };
    }

    /// The file the map is read from, relative to the install root.
    #[must_use]
    pub fn path(&self) -> &str
    {
        return &self.path;
    }

    /// The full map's width and height in pixels.
    #[must_use]
    pub fn side(&self) -> u32
    {
        return self.side;
    }

    /// Why the sharper tile archive was not used, when it could not be read.
    #[must_use]
    pub fn skipped(&self) -> Option<&CodecError>
    {
        return self.skipped.as_ref();
    }

    /// Stitch the whole map into one image, halved as often as `max_side`
    /// needs. Beyond the image itself, only one row of texture blocks and the
    /// inflate window are held.
    pub fn decode<S: FileSource>(&self, source: &S, max_side: u32) -> Result<MapImage, CodecError>
    {
        let mut canvas = MapCanvas::new(self.side, max_side)?;
        let mut open: Option<(EntryRange, ResourceReader<'_, S>)> = None;
        for piece in &self.pieces
        {
            let mut reader = match open.take()
            {
                // The quarters share one resource, in ascending data order.
                Some((range, reader)) if range == piece.range => reader,
                _ => ResourceReader::open(source, &self.path, piece.range)?,
            };
            let [column, row] = piece.cell;
            let placement = Placement {
                origin: [
                    to_usize(column.saturating_mul(self.piece_side))?,
                    to_usize(row.saturating_mul(self.piece_side))?,
                ],
                shift: piece.shift,
            };
            canvas
                .place(&mut reader, &piece.texture, &placement)
                .map_err(|err| {
                    return err.within(&format!("decode `{}` in `{}`", piece.texture.name, self.path));
                })?;
            open = Some((piece.range, reader));
        }
        return canvas.into_image();
    }

    /// A map of `grid_side` by `grid_side` equal pieces.
    fn of_pieces(path: String, grid_side: u32, pieces: Vec<Piece>) -> Result<Self, CodecError>
    {
        let piece_side = pieces
            .first()
            .map(|piece| piece.texture.width)
            .ok_or_else(|| CodecError::new(format!("`{path}` has no map textures")))?;
        for piece in &pieces
        {
            if piece.texture.width != piece_side || piece.texture.height != piece_side
            {
                return Err(CodecError::new(format!(
                    "`{}` in `{path}` is {}x{}, but the other map textures are {piece_side}x{piece_side}",
                    piece.texture.name, piece.texture.width, piece.texture.height
                )));
            }
        }
        return Ok(Self {
            path,
            piece_side,
            side: piece_side.saturating_mul(grid_side),
            pieces,
            skipped: None,
        });
    }
}

fn tile_map<S, F>(source: &S, path: String, cipher: F) -> Result<PauseMap, CodecError>
where
    S: FileSource,
    F: FnOnce() -> Result<ArchiveCipher, CodecError>,
{
    let archive = ImageArchive::open(source, &path, cipher)?;
    let mut pieces = Vec::new();
    for row in 0..GRID_SIDE
    {
        for column in 0..GRID_SIDE
        {
            let number = row.saturating_mul(GRID_SIDE).saturating_add(column);
            let name = format!("fradar{number:02}");
            let Some(range) = archive.entry(&format!("{name}.wtd")) else
            {
                continue;
            };
            let texture = dictionary(source, &path, range)?
                .into_iter()
                .find(|texture| texture.name == name)
                .ok_or_else(|| CodecError::new(format!("`{path}` has no texture `{name}`")))?;
            pieces.push(Piece { range, texture, cell: [column, row], shift: [0, 0] });
        }
    }
    return PauseMap::of_pieces(path, GRID_SIDE, pieces);
}

fn quarter_map<S: FileSource>(source: &S, path: String) -> Result<PauseMap, CodecError>
{
    let length = source.file_len(&path)?.unwrap_or(0);
    let range = EntryRange { offset: 0, length };
    let textures = dictionary(source, &path, range)?;
    let mut pieces = Vec::with_capacity(QUARTERS.len());
    for (name, cell) in QUARTERS
    {
        let texture = textures
            .iter()
            .find(|texture| texture.name == name)
            .cloned()
            .ok_or_else(|| CodecError::new(format!("`{path}` has no texture `{name}`")))?;
        let [share, whole] = QUARTER_SHIFT;
        let distance = texture.width.saturating_mul(share).div_euclid(whole);
        let distance = isize::try_from(distance).unwrap_or(0);
        let inwards = |cell: u32| if cell == 0 { distance } else { distance.saturating_neg() };
        let shift = cell.map(inwards);
        pieces.push(Piece { range, texture, cell, shift });
    }
    pieces.sort_by_key(|piece| piece.texture.data_offset);
    return PauseMap::of_pieces(path, 2, pieces);
}

fn dictionary<S: FileSource>(
    source: &S,
    path: &str,
    range: EntryRange,
) -> Result<Vec<Texture>, CodecError>
{
    return ResourceReader::open(source, path, range)
        .and_then(|mut reader| read_textures(&mut reader))
        .map_err(|err| err.within(&format!("read `{path}`")));
}
