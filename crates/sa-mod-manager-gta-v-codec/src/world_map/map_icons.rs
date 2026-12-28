//! The marks of the game's own map. They are cells of one sheet, which lies in the
//! archive with the radar tiles, in the order of the game's numbers for them.
//!
//! The sheet has no names for its cells, so a mark is named by its place, as a
//! radar tile is: `blips_texturesheet_ng/1_8` is the ninth cell of the second row.
//! The pictures are white with a black edge, and the game paints each in the colour
//! of whom it belongs to. A colour after the place does the same:
//! `blips_texturesheet_ng/1_8#6cb7d6`. Which cell is which mark, and the colours,
//! are in `docs/formats/gta-v-save.md`.

use std::ops::ControlFlow;

use super::pixels::{RGBA_BYTES, decode_blocks};
use super::resource::read_named_texture;
use super::{Archive, MAP_ARCHIVE, MapImage};
use crate::CodecError;

const SHEET: &str = "blips_texturesheet_ng";
/// How many cells lie along each side of the sheet.
const CELLS: usize = 16;
/// The digits of a colour: two each for red, green and blue.
const COLOUR_DIGITS: usize = 6;
const WHITE: [u8; 3] = [u8::MAX; 3];

/// One mark, by its place on the sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapIcon
{
    pub name: String,
    pub picture: MapImage,
}

/// The marks called `names`, or all of them, white. A name that stands for no mark
/// is left out. `read` returns the asked bytes of [`MAP_ARCHIVE`], which is
/// `archive_size` bytes long.
///
/// # Errors
///
/// When the archive cannot be read, or holds no sheet of marks that can be used.
pub fn read_map_icons(
    archive_size: u64,
    read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>,
    names: Option<&[String]>,
) -> Result<Vec<MapIcon>, CodecError>
{
    let sheet = Sheet::find(&mut Archive { name: MAP_ARCHIVE, size: archive_size, read })?;
    let icon = |name: String| -> Option<MapIcon>
    {
        let mark = Mark::from_name(&name)?;
        return Some(MapIcon { name, picture: sheet.cut(&mark)? });
    };
    if let Some(names) = names
    {
        return Ok(names.iter().cloned().filter_map(icon).collect());
    }
    let places = (0..CELLS).flat_map(|row| return (0..CELLS).map(move |column| return (row, column)));
    return Ok(places.filter_map(|(row, column)| return icon(format!("{SHEET}/{row}_{column}"))).collect());
}

/// What a name asks for.
struct Mark
{
    row: usize,
    column: usize,
    colour: [u8; 3],
}

impl Mark
{
    fn from_name(name: &str) -> Option<Self>
    {
        let place = name.strip_prefix(SHEET)?.strip_prefix('/')?;
        let (place, colour) = match place.split_once('#')
        {
            Some((place, colour)) => (place, colour_of(colour)?),
            None => (place, WHITE),
        };
        let (row, column) = place.split_once('_')?;
        let (row, column) = (row.parse().ok()?, column.parse().ok()?);
        return (row < CELLS && column < CELLS).then_some(Self { row, column, colour });
    }
}

fn colour_of(digits: &str) -> Option<[u8; 3]>
{
    if digits.len() != COLOUR_DIGITS || !digits.bytes().all(|digit| return digit.is_ascii_hexdigit())
    {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    return Some([red, green, blue]);
}

/// The decoded sheet.
struct Sheet
{
    /// The bytes in a line of the sheet, and in a line of one cell.
    row_bytes: usize,
    cell_row_bytes: usize,
    cell_width: usize,
    cell_height: usize,
    rgba: Vec<u8>,
}

impl Sheet
{
    fn find(archive: &mut Archive<'_>) -> Result<Self, CodecError>
    {
        let mut found = None;
        archive.visit_resources(&mut |archive, block_at| {
            found = read_named_texture(archive, block_at, SHEET)?;
            return Ok(if found.is_some() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) });
        })?;
        let texture = found.ok_or_else(|| {
            return CodecError::usage(format!("`{MAP_ARCHIVE}` holds no `{SHEET}`, the sheet with the marks of the map"));
        })?;
        let sheet = || -> Option<Self>
        {
            if texture.width.checked_rem(CELLS)? != 0 || texture.height.checked_rem(CELLS)? != 0
            {
                return None;
            }
            let cell_width = texture.width.checked_div(CELLS)?;
            return Some(Self {
                row_bytes: texture.width.checked_mul(RGBA_BYTES)?,
                cell_row_bytes: cell_width.checked_mul(RGBA_BYTES)?,
                cell_width,
                cell_height: texture.height.checked_div(CELLS)?,
                rgba: decode_blocks(&texture)?,
            });
        };
        return sheet().ok_or_else(|| {
            let (width, height) = (texture.width, texture.height);
            return CodecError::usage(format!("`{SHEET}` of {width}x{height} pixels has no {CELLS}x{CELLS} marks"));
        });
    }

    /// The picture of `mark` in its colour. `None` when the cell is empty.
    fn cut(&self, mark: &Mark) -> Option<MapImage>
    {
        let left = mark.column.checked_mul(self.cell_row_bytes)?;
        let cell = left..left.checked_add(self.cell_row_bytes)?;
        let top = mark.row.checked_mul(self.cell_height)?;
        let mut rgba = Vec::new();
        for line in self.rgba.chunks_exact(self.row_bytes).skip(top).take(self.cell_height)
        {
            for pixel in line.get(cell.clone())?.as_chunks::<RGBA_BYTES>().0
            {
                rgba.extend_from_slice(&painted(*pixel, mark.colour));
            }
        }
        if rgba.as_chunks::<RGBA_BYTES>().0.iter().all(|[_, _, _, alpha]| return *alpha == 0)
        {
            return None;
        }
        return Some(MapImage {
            width: u32::try_from(self.cell_width).ok()?,
            height: u32::try_from(self.cell_height).ok()?,
            rgba,
        });
    }
}

/// White becomes the colour and black stays black.
fn painted(pixel: [u8; RGBA_BYTES], colour: [u8; 3]) -> [u8; RGBA_BYTES]
{
    let [red, green, blue, alpha] = pixel;
    let [over_red, over_green, over_blue] = colour;
    let part = |light: u8, colour: u8| -> u8
    {
        let product = u32::from(light).saturating_mul(u32::from(colour));
        let rounded = product.saturating_add(127).checked_div(255).unwrap_or(0);
        return u8::try_from(rounded).unwrap_or(u8::MAX);
    };
    return [part(red, over_red), part(green, over_green), part(blue, over_blue), alpha];
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
