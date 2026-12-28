//! The whole map as one picture of a wanted size. It is painted from the next larger
//! level and averaged down to the exact size, in small pieces on several threads. It
//! is handed over strip by strip, because a large one would fill the memory.

use std::sync::{Mutex, PoisonError};

use eframe::egui::{Color32, ColorImage};

use super::super::map_enlarged::PixelArea;
use super::{ENLARGED_LEVELS, MapPicture, PIXEL_BYTES, color_and_alpha};

/// A thread paints this many rows, in pieces of this width.
const ROWS: usize = 64;
const COLUMNS: usize = 512;

/// The pixels of a level that one new pixel covers, along one side.
struct Covered
{
    first: usize,
    /// How much of each of them, one after the other.
    shares: Vec<f32>,
}

impl MapPicture
{
    /// Width and height of the picture with a longer side of `longest`.
    pub(crate) fn size_with(&self, longest: usize) -> [usize; 2]
    {
        let own = self.size();
        let side = own[0].max(own[1]).max(1);
        return own.map(|length| return length.saturating_mul(longest).saturating_add(side / 2).checked_div(side).unwrap_or(1).max(1));
    }

    /// The longest side that is still painted and not only stretched.
    pub(crate) fn longest_side(&self) -> usize
    {
        let [width, height] = self.level_size(self.finest());
        return width.max(height);
    }

    /// Paint the picture in this size and give it to `take` from top to bottom, some
    /// rows of red, green, blue and alpha at a time. What `take` fails with ends it.
    pub(crate) fn whole<Failure>(&self, size: [usize; 2], mut take: impl FnMut(&[u8]) -> Result<(), Failure>) -> Result<(), Failure>
    {
        let threads = std::thread::available_parallelism().map_or(1, |count| return count.get().div_ceil(2));
        let strip = ROWS.saturating_mul(threads);
        for top in (0..size[1]).step_by(strip)
        {
            take(&self.strip(size, top, size[1].saturating_sub(top).min(strip), threads))?;
        }
        return Ok(());
    }

    /// Some rows of the picture, from `top` on.
    fn strip(&self, size: [usize; 2], top: usize, rows: usize, threads: usize) -> Vec<u8>
    {
        let level = self.level_that_fills(size);
        let row_bytes = size[0].saturating_mul(PIXEL_BYTES).max(1);
        let mut bytes = vec![0_u8; row_bytes.saturating_mul(rows)];
        let bands = Mutex::new(bytes.chunks_mut(row_bytes.saturating_mul(ROWS)).enumerate());
        std::thread::scope(|scope| {
            for _ in 0..threads
            {
                scope.spawn(|| {
                    loop
                    {
                        // The lock is held only to take a band, not to paint it.
                        let next = bands.lock().unwrap_or_else(PoisonError::into_inner).next();
                        let Some((index, band)) = next else
                        {
                            return;
                        };
                        self.paint_band(level, size, top.saturating_add(index.saturating_mul(ROWS)), band);
                    }
                });
            }
        });
        return bytes;
    }

    /// The smallest level that is not smaller than this size.
    fn level_that_fills(&self, size: [usize; 2]) -> usize
    {
        let fills = |level: &usize| return self.level_size(*level).iter().zip(size).all(|(side, wanted)| return *side >= wanted);
        return (self.finest()..=self.coarsest()).rev().find(fills).unwrap_or(self.finest());
    }

    /// Paint some rows of the picture, from `top` on.
    fn paint_band(&self, level: usize, size: [usize; 2], top: usize, band: &mut [u8])
    {
        let whole = self.level_size(level);
        let row_bytes = size[0].saturating_mul(PIXEL_BYTES);
        let rows: Vec<Covered> =
            (0..band.len().checked_div(row_bytes).unwrap_or(0)).map(|row| return covered(top.saturating_add(row), size[1], whole[1])).collect();
        for left in (0..size[0]).step_by(COLUMNS)
        {
            let width = size[0].saturating_sub(left).min(COLUMNS);
            let columns: Vec<Covered> = (0..width).map(|column| return covered(left.saturating_add(column), size[0], whole[0])).collect();
            let Some((area, piece)) = area_of(&columns, &rows).and_then(|area| return Some((area, self.piece(level, area)?))) else
            {
                continue;
            };
            for (row, line) in rows.iter().zip(band.chunks_mut(row_bytes))
            {
                let place = line.get_mut(left.saturating_mul(PIXEL_BYTES)..).unwrap_or_default();
                for (column, pixel) in columns.iter().zip(place.chunks_exact_mut(PIXEL_BYTES))
                {
                    pixel.copy_from_slice(&color_and_alpha(mean(&piece, area, column, row)));
                }
            }
        }
    }

    /// A part of any level.
    fn piece(&self, level: usize, area: PixelArea) -> Option<ColorImage>
    {
        let Some(stored) = level.checked_sub(ENLARGED_LEVELS) else
        {
            return self.enlarged(level, area);
        };
        let picture = self.levels.get(stored)?;
        let side = |length: i32| return usize::try_from(length).ok();
        let ([left, top], [width, height]) = ([side(area.left)?, side(area.top)?], [side(area.width)?, side(area.height)?]);
        let rows = picture.pixels.chunks_exact(picture.width().max(1)).skip(top).take(height);
        let pixels = rows.flat_map(|row| return row.iter().skip(left).take(width).copied()).collect();
        return Some(ColorImage { size: [width, height], pixels });
    }
}

/// Which pixels of a level that is `whole` long the pixel `at` of `size` covers.
fn covered(at: usize, size: usize, whole: usize) -> Covered
{
    // Reckoned in parts of a pixel that both lengths divide, so nothing is rounded.
    let (from, to) = (at.saturating_mul(whole), at.saturating_add(1).saturating_mul(whole));
    let size = size.max(1);
    let first = from.div_euclid(size);
    let last = to.saturating_sub(1).div_euclid(size);
    let shares = (first..=last).map(|pixel| {
        let (start, end) = (pixel.saturating_mul(size).max(from), pixel.saturating_add(1).saturating_mul(size).min(to));
        // cast: allow a share of one pixel, whose parts are few
        return end.saturating_sub(start) as f32 / whole.max(1) as f32;
    });
    return Covered { first, shares: shares.collect() };
}

/// The part of a level that these columns and rows cover together.
fn area_of(columns: &[Covered], rows: &[Covered]) -> Option<PixelArea>
{
    let side = |covered: &[Covered]| {
        let (first, last) = (covered.first()?, covered.last()?);
        let end = last.first.checked_add(last.shares.len())?;
        return Some((i32::try_from(first.first).ok()?, i32::try_from(end.checked_sub(first.first)?).ok()?));
    };
    let ((left, width), (top, height)) = (side(columns)?, side(rows)?);
    return Some(PixelArea { left, top, width, height });
}

/// The mean colour of the pixels that one new pixel covers.
fn mean(piece: &ColorImage, area: PixelArea, column: &Covered, row: &Covered) -> Color32
{
    let from = |first: usize, start: i32| return first.saturating_sub(usize::try_from(start).unwrap_or(0));
    let (left, top) = (from(column.first, area.left), from(row.first, area.top));
    let mut sum = [0.0_f32; PIXEL_BYTES];
    for (down, high) in row.shares.iter().enumerate()
    {
        let start = top.saturating_add(down).saturating_mul(piece.width()).saturating_add(left);
        for (pixel, wide) in piece.pixels.iter().skip(start).zip(&column.shares)
        {
            for (total, channel) in sum.iter_mut().zip(pixel.to_array())
            {
                *total += f32::from(channel) * high * wide;
            }
        }
    }
    // cast: allow the value is rounded and kept between 0 and 255
    let [red, green, blue, alpha] = sum.map(|channel| return channel.round().clamp(0.0, 255.0) as u8);
    return Color32::from_rgba_premultiplied(red, green, blue, alpha);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::MapImage;

    /// Four fields of one colour each.
    fn fields(width: u32, height: u32) -> MapPicture
    {
        let color = |column: u32, row: u32| -> [u8; 4] {
            return match (column < width / 2, row < height / 2)
            {
                (true, true) => [200, 30, 30, 255],
                (false, true) => [30, 200, 30, 255],
                (true, false) => [30, 30, 200, 255],
                (false, false) => [220, 220, 220, 255],
            };
        };
        let rgba = (0..height).flat_map(|row| return (0..width).flat_map(move |column| return color(column, row))).collect();
        return MapPicture::build(&MapImage { width, height, rgba }).expect("a picture");
    }

    fn at(bytes: &[u8], width: usize, column: usize, row: usize) -> &[u8]
    {
        let line = bytes.chunks_exact(width.saturating_mul(PIXEL_BYTES)).nth(row).expect("a row");
        return line.chunks_exact(PIXEL_BYTES).nth(column).expect("a pixel");
    }

    fn painted(picture: &MapPicture, size: [usize; 2]) -> Vec<u8>
    {
        let mut bytes = Vec::new();
        let taken = picture.whole(size, |rows| {
            bytes.extend_from_slice(rows);
            return Ok::<(), String>(());
        });
        taken.expect("painted");
        return bytes;
    }

    #[test]
    fn a_see_through_side_leaves_no_dark_seam()
    {
        let pixel = |column: u32| return if column < 150 { [200, 160, 120, 255] } else { [0, 0, 0, 0] };
        let rgba = (0..200).flat_map(|_| return (0..300).flat_map(pixel)).collect();
        let picture = MapPicture::build(&MapImage { width: 300, height: 200, rgba }).expect("a picture");
        for longest in [200, 300, 900]
        {
            for pixel in painted(&picture, picture.size_with(longest)).chunks_exact(PIXEL_BYTES).filter(|pixel| return pixel.last() > Some(&60))
            {
                assert!(pixel.iter().zip([200_u8, 160, 120]).all(|(one, other)| return one.abs_diff(other) <= 4), "{longest}: {pixel:?}");
            }
        }
    }

    #[test]
    fn a_whole_picture_has_the_wanted_size_and_every_field_in_its_place()
    {
        let picture = fields(300, 200);
        for longest in [100, 300, 450, 1000]
        {
            let size = picture.size_with(longest);
            assert_eq!(size, [longest, longest * 2 / 3 + usize::from(longest * 2 % 3 == 2)], "the shape is kept");
            let bytes = painted(&picture, size);
            assert_eq!(bytes.len(), size[0] * size[1] * PIXEL_BYTES);
            let near = |column: usize, row: usize, wanted: [u8; 3]| {
                let found = at(&bytes, size[0], column, row);
                assert!(found.iter().zip(wanted).all(|(one, other)| return one.abs_diff(other) <= 1), "{longest}: {found:?} at {column}, {row}");
            };
            let ([right, bottom], [left, top]) = ([size[0] - 1, size[1] - 1], [size[0] / 2 - 4, size[1] / 2 - 4]);
            near(0, 0, [200, 30, 30]);
            near(left, top, [200, 30, 30]);
            near(right, 0, [30, 200, 30]);
            near(left + 8, top, [30, 200, 30]);
            near(0, bottom, [30, 30, 200]);
            near(right, bottom, [220, 220, 220]);
        }
    }

    #[test]
    fn the_shares_of_a_pixel_make_one()
    {
        for (size, whole) in [(3, 4), (8192, 12288), (7, 7), (5461, 6144)]
        {
            for at in [0, 1, size - 1]
            {
                let covered = covered(at, size, whole);
                let sum: f32 = covered.shares.iter().sum();
                assert!((sum - 1.0).abs() < 0.001, "{at} of {size} from {whole}: {sum}");
                assert!(covered.first + covered.shares.len() <= whole);
            }
        }
    }
}
