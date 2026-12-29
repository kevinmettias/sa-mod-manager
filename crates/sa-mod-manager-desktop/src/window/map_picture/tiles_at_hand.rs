//! The tiles of the world that some rows of a whole picture lie on. A tile takes long to
//! paint, so each is painted once and stays until the rows below it are written.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Mutex, PoisonError};

use eframe::egui::{Color32, ColorImage};

use super::super::map_enlarged::PixelArea;
use super::TILE_SIDE;
use crate::capabilities::world_map::satellite::Satellite;

/// Paints the tile of a row and a column, with its border.
type PaintTile<'a> = Box<dyn Fn([usize; 2]) -> Result<Option<ColorImage>, String> + Sync + 'a>;

pub(super) struct TilesAtHand<'a>
{
    paint: PaintTile<'a>,
    /// How many tiles lie beside each other.
    columns: usize,
    /// Each with its border, by its row and its column.
    tiles: BTreeMap<[usize; 2], ColorImage>,
}

impl<'a> TilesAtHand<'a>
{
    /// Those of a level that is so many points wide.
    pub(super) fn new(width: usize, paint: PaintTile<'a>) -> Self
    {
        return Self { paint, columns: width.div_ceil(TILE_SIDE), tiles: BTreeMap::new() };
    }

    /// Have the tiles for these rows of the level, and let go of the ones above them.
    pub(super) fn fetch(&mut self, rows: &Range<usize>) -> Result<(), String>
    {
        let first = rows.start / TILE_SIDE;
        self.tiles.retain(|[row, _], _| return *row >= first);
        let of_row = |row: usize| return (0..self.columns).map(move |column| return [row, column]);
        let missing: Vec<[usize; 2]> = (first..rows.end.div_ceil(TILE_SIDE)).flat_map(of_row).filter(|place| return !self.tiles.contains_key(place)).collect();
        let (left, painted) = (Mutex::new(missing.into_iter()), Mutex::new(Vec::new()));
        let paint = || {
            loop
            {
                // The lock is held only to take a place, not to paint it.
                let next = left.lock().unwrap_or_else(PoisonError::into_inner).next();
                let Some(place) = next else
                {
                    return Ok(());
                };
                let tile = (self.paint)(place)?;
                painted.lock().unwrap_or_else(PoisonError::into_inner).extend(tile.map(|tile| return (place, tile)));
            }
        };
        std::thread::scope(|scope| {
            let threads: Vec<_> = (0..Satellite::threads()).map(|_| return scope.spawn(paint)).collect();
            return threads.into_iter().try_for_each(|thread| return thread.join().unwrap_or_else(|_| return Err("painting the world ended with an error".to_string())));
        })?;
        self.tiles.extend(painted.into_inner().unwrap_or_else(PoisonError::into_inner));
        return Ok(());
    }

    /// A part of the level that lies on these tiles.
    pub(super) fn part(&self, area: PixelArea) -> Option<ColorImage>
    {
        let side = |length: i32| return usize::try_from(length).ok();
        let (left, top, width, height) = (side(area.left)?, side(area.top)?, side(area.width)?, side(area.height)?);
        let right = left.checked_add(width)?;
        let mut pixels: Vec<Color32> = Vec::with_capacity(width.checked_mul(height)?);
        for row in top..top.checked_add(height)?
        {
            let mut at = left;
            while at < right
            {
                let tile = self.tiles.get(&[row / TILE_SIDE, at / TILE_SIDE])?;
                let within = at % TILE_SIDE;
                let count = right.saturating_sub(at).min(TILE_SIDE.saturating_sub(within));
                // The border of a tile is one pixel wide.
                let start = (row % TILE_SIDE).checked_add(1)?.checked_mul(tile.width())?.checked_add(within)?.checked_add(1)?;
                pixels.extend_from_slice(tile.pixels.get(start..start.checked_add(count)?)?);
                at = at.checked_add(count)?;
            }
        }
        return Some(ColorImage { size: [width, height], pixels });
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    /// A point of a level that is told by its colour.
    fn point(column: usize, row: usize) -> Color32
    {
        return Color32::from_rgb((column % 251) as u8, (row % 241) as u8, (column / 251 * 16 + row / 241) as u8);
    }

    /// A tile of a level of 1200 by 900 points, whose border is white.
    fn tile([row, column]: [usize; 2]) -> ColorImage
    {
        let size = [(1200 - column * TILE_SIDE).min(TILE_SIDE) + 2, (900 - row * TILE_SIDE).min(TILE_SIDE) + 2];
        let mut image = ColorImage::new(size, Color32::WHITE);
        for (down, across) in (1..size[1] - 1).flat_map(|down| return (1..size[0] - 1).map(move |across| return (down, across)))
        {
            image.pixels[down * size[0] + across] = point(column * TILE_SIDE + across - 1, row * TILE_SIDE + down - 1);
        }
        return image;
    }

    #[test]
    fn a_part_is_put_together_from_the_tiles_it_lies_on_and_each_is_painted_once()
    {
        let painted = Mutex::new(Vec::new());
        let paint = |place: [usize; 2]| {
            painted.lock().expect("nobody failed").push(place);
            return Ok(Some(tile(place)));
        };
        let mut tiles = TilesAtHand::new(1200, Box::new(paint));
        tiles.fetch(&(0..300)).expect("painted");
        tiles.fetch(&(300..600)).expect("painted");
        let part = tiles.part(PixelArea { left: 400, top: 480, width: 700, height: 100 }).expect("it is at hand");
        assert_eq!(part.size, [700, 100]);
        for (column, row) in [(0, 0), (109, 29), (110, 30), (619, 30), (620, 99), (699, 99)]
        {
            assert_eq!(part.pixels[row * 700 + column], point(400 + column, 480 + row), "{column}, {row}");
        }
        tiles.fetch(&(600..900)).expect("painted");
        assert!(tiles.part(PixelArea { left: 0, top: 480, width: 10, height: 10 }).is_none(), "the rows above are written");
        assert!(tiles.part(PixelArea { left: 1190, top: 890, width: 10, height: 10 }).is_some());
        drop(tiles);
        let mut painted = painted.into_inner().expect("nobody failed");
        painted.sort_unstable();
        assert_eq!(painted, [[0, 0], [0, 1], [0, 2], [1, 0], [1, 1], [1, 2]]);
    }

    #[test]
    fn a_tile_that_cannot_be_painted_is_an_error_and_no_hole()
    {
        let paint = |[_, column]: [usize; 2]| return if column == 1 { Err("the archive is torn".to_string()) } else { Ok(Some(tile([0, column]))) };
        assert_eq!(TilesAtHand::new(1200, Box::new(paint)).fetch(&(0..100)), Err("the archive is torn".to_string()));
    }
}
