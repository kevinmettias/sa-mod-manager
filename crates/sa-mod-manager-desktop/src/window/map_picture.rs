//! The map picture in several sizes. Drawing picks the size that matches the
//! zoom, so a map shown small is averaged down instead of dropping pixels, and
//! only the tiles in sight become textures.

use eframe::egui::{Color32, ColorImage};
use crate::capabilities::world_map::MapImage;

/// The side of one square tile, in picture pixels.
pub(crate) const TILE_SIDE: usize = 512;

/// Halving stops once the longer side is this short.
const SMALLEST_SIDE: usize = 512;

/// Bytes of one RGBA pixel.
const PIXEL_BYTES: usize = 4;

pub(crate) struct MapPicture
{
    /// Full size first, each next one half as large.
    levels: Vec<ColorImage>,
    /// What most of the picture's edge looks like: the sea around an island.
    edge: Option<Color32>,
}

impl MapPicture
{
    /// Every size of a decoded image; `None` for one without pixels.
    pub(crate) fn build(image: &MapImage) -> Option<Self>
    {
        let width = usize::try_from(image.width).ok()?;
        let height = usize::try_from(image.height).ok()?;
        let expected = width.checked_mul(height)?.checked_mul(PIXEL_BYTES)?;
        if expected == 0 || image.rgba.len() != expected
        {
            return None;
        }
        let pixels = image
            .rgba
            .chunks_exact(PIXEL_BYTES)
            .map(|pixel| match *pixel
            {
                [red, green, blue, alpha] => Color32::from_rgba_unmultiplied(red, green, blue, alpha),
                _ => Color32::TRANSPARENT,
            })
            .collect();
        let mut levels = vec![ColorImage { size: [width, height], pixels }];
        while let Some(last) = levels.last()
            && last.width().max(last.height()) > SMALLEST_SIDE
        {
            let next = halved(last);
            levels.push(next);
        }
        let edge = levels.last().and_then(edge_color);
        return Some(Self { levels, edge });
    }

    /// The colour that goes on around the picture.
    pub(crate) fn edge(&self) -> Option<Color32>
    {
        return self.edge;
    }

    /// Width and height of the full-size picture.
    pub(crate) fn size(&self) -> [usize; 2]
    {
        return self.levels.first().map_or([1, 1], |level| return level.size);
    }

    /// The smallest level that still has a pixel for every pixel on screen,
    /// where `shown` is how many screen pixels one picture pixel covers.
    pub(crate) fn level_for(&self, shown: f32) -> usize
    {
        let mut level = 0usize;
        let mut covered = shown * 2.0;
        while covered <= 1.0 && level.saturating_add(1) < self.levels.len()
        {
            level = level.saturating_add(1);
            covered *= 2.0;
        }
        return level;
    }

    /// The smallest level, which is one tile or little more.
    pub(crate) fn coarsest(&self) -> usize
    {
        return self.levels.len().saturating_sub(1);
    }

    pub(crate) fn level_size(&self, level: usize) -> [usize; 2]
    {
        return self.levels.get(level).map_or([1, 1], |picture| return picture.size);
    }

    /// One tile with a one-pixel border taken from its neighbours, so linear
    /// filtering leaves no seam between two tiles. Returns the tile's own width
    /// and height, without the border, beside the pixels.
    pub(crate) fn tile(&self, level: usize, column: usize, row: usize) -> Option<([usize; 2], ColorImage)>
    {
        let picture = self.levels.get(level)?;
        let left = column.checked_mul(TILE_SIDE)?;
        let top = row.checked_mul(TILE_SIDE)?;
        let width = picture.width().checked_sub(left)?.min(TILE_SIDE);
        let height = picture.height().checked_sub(top)?.min(TILE_SIDE);
        if width == 0 || height == 0
        {
            return None;
        }
        let last_column = picture.width().saturating_sub(1);
        let last_row = picture.height().saturating_sub(1);
        let bordered = [width.saturating_add(2), height.saturating_add(2)];
        let mut pixels = Vec::with_capacity(bordered[0].saturating_mul(bordered[1]));
        for y in 0..bordered[1]
        {
            let source_y = top.saturating_add(y).saturating_sub(1).min(last_row);
            let start = source_y.saturating_mul(picture.width());
            for x in 0..bordered[0]
            {
                let source_x = left.saturating_add(x).saturating_sub(1).min(last_column);
                let pixel = picture.pixels.get(start.saturating_add(source_x)).copied();
                pixels.push(pixel.unwrap_or(Color32::TRANSPARENT));
            }
        }
        return Some(([width, height], ColorImage { size: bordered, pixels }));
    }
}

/// Colours that differ by less than this count as one along the edge.
const EDGE_STEP: u8 = 24;

/// The colour that most of the edge has, as the average of the pixels like it.
/// `None` for a picture whose edge is see-through.
fn edge_color(picture: &ColorImage) -> Option<Color32>
{
    let width = picture.width();
    let rows = picture.pixels.chunks_exact(width.max(1));
    let last_row = picture.height().saturating_sub(1);
    let mut alike: std::collections::BTreeMap<[u8; 3], (u32, [u32; 3])> = std::collections::BTreeMap::new();
    for (index, row) in rows.enumerate()
    {
        let is_end = index == 0 || index == last_row;
        let inner = if is_end { row } else { &[] };
        let sides = [row.first(), row.last()].into_iter().flatten().filter(|_| return !is_end);
        for pixel in inner.iter().chain(sides).filter(|pixel| return pixel.is_opaque())
        {
            let channels = [pixel.r(), pixel.g(), pixel.b()];
            let (count, sums) = alike.entry(channels.map(|channel| return channel / EDGE_STEP)).or_default();
            *count = count.saturating_add(1);
            for (sum, channel) in sums.iter_mut().zip(channels)
            {
                *sum = sum.saturating_add(u32::from(channel));
            }
        }
    }
    let (count, sums) = alike.into_values().max_by_key(|(count, _)| return *count)?;
    let [red, green, blue] = sums.map(|sum| return u8::try_from(sum.checked_div(count).unwrap_or(0)).unwrap_or(u8::MAX));
    return Some(Color32::from_rgb(red, green, blue));
}

/// The picture at half its size: every pixel is the average of the two by two
/// it replaces. An odd last row or column is averaged with itself.
fn halved(picture: &ColorImage) -> ColorImage
{
    let width = picture.width().div_ceil(2).max(1);
    let height = picture.height().div_ceil(2).max(1);
    let mut pixels = Vec::with_capacity(width.saturating_mul(height));
    let rows: Vec<&[Color32]> = picture.pixels.chunks_exact(picture.width().max(1)).collect();
    for pair in rows.chunks(2)
    {
        let Some(upper) = pair.first() else
        {
            continue;
        };
        let lower = pair.get(1).unwrap_or(upper);
        for (above, below) in upper.chunks(2).zip(lower.chunks(2))
        {
            pixels.push(average(above, below));
        }
    }
    return ColorImage { size: [width, height], pixels };
}

fn average(above: &[Color32], below: &[Color32]) -> Color32
{
    let mut sums = [0u16; PIXEL_BYTES];
    let mut count = 0u16;
    for pixel in above.iter().chain(below)
    {
        for (sum, channel) in sums.iter_mut().zip(pixel.to_array())
        {
            *sum = sum.saturating_add(u16::from(channel));
        }
        count = count.saturating_add(1);
    }
    let [red, green, blue, alpha] =
        sums.map(|sum| return u8::try_from(sum.checked_div(count).unwrap_or(0)).unwrap_or(u8::MAX));
    return Color32::from_rgba_premultiplied(red, green, blue, alpha);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A picture whose left half is black and right half white.
    fn two_halves(width: u32, height: u32) -> MapImage
    {
        let mut rgba = Vec::new();
        for _ in 0..height
        {
            for x in 0..width
            {
                let shade = if x < width / 2 { 0 } else { 255 };
                rgba.extend_from_slice(&[shade, shade, shade, 255]);
            }
        }
        return MapImage { width, height, rgba };
    }

    #[test]
    fn a_picture_is_halved_until_it_is_small_and_keeps_its_shape()
    {
        let picture = MapPicture::build(&two_halves(2048, 1024)).expect("a picture");
        assert_eq!(picture.size(), [2048, 1024]);
        assert_eq!(picture.levels.len(), 3);
        assert_eq!(picture.level_size(1), [1024, 512]);
        assert_eq!(picture.level_size(2), [512, 256]);
        let smallest = picture.levels.last().expect("a level");
        assert_eq!(smallest.pixels.first().copied(), Some(Color32::BLACK));
        assert_eq!(smallest.pixels.get(511).copied(), Some(Color32::WHITE));
        assert_eq!(smallest.pixels.len(), 512 * 256);
    }

    #[test]
    fn what_most_of_the_edge_looks_like_goes_on_around_the_picture()
    {
        let mut image = two_halves(400, 300);
        let picture = MapPicture::build(&image).expect("a picture");
        assert!([Color32::BLACK, Color32::WHITE].contains(&picture.edge().expect("an edge")));
        // A sea around an island that touches the top.
        for (index, pixel) in image.rgba.chunks_exact_mut(4).enumerate()
        {
            let (x, y) = (index % 400, index / 400);
            let is_land = (100..250).contains(&x) && y < 200;
            pixel.copy_from_slice(if is_land { &[40, 120, 40, 255] } else { &[110, 140, 180, 255] });
        }
        assert_eq!(MapPicture::build(&image).expect("a picture").edge(), Some(Color32::from_rgb(110, 140, 180)));
        image.rgba.fill(0);
        assert_eq!(MapPicture::build(&image).expect("a picture").edge(), None);
    }

    #[test]
    fn the_level_follows_the_zoom()
    {
        let picture = MapPicture::build(&two_halves(2048, 1024)).expect("a picture");
        assert_eq!(picture.level_for(4.0), 0, "magnified: full size");
        assert_eq!(picture.level_for(0.6), 0, "a halved picture would be stretched");
        assert_eq!(picture.level_for(0.5), 1);
        assert_eq!(picture.level_for(0.01), 2, "never below the smallest");
    }

    #[test]
    fn tiles_cover_the_picture_and_carry_their_neighbours_edge()
    {
        let picture = MapPicture::build(&two_halves(1100, 700)).expect("a picture");
        let (size, tile) = picture.tile(0, 1, 0).expect("the second tile");
        assert_eq!(size, [512, 512]);
        assert_eq!(tile.size, [514, 514]);
        // The border column at the left belongs to the first tile's last column.
        assert_eq!(tile.pixels.first().copied(), Some(Color32::BLACK));
        let (size, _) = picture.tile(0, 2, 1).expect("the last tile");
        assert_eq!(size, [1100 - 1024, 700 - 512]);
        assert!(picture.tile(0, 3, 0).is_none());
        assert!(picture.tile(9, 0, 0).is_none());
    }

    #[test]
    fn an_image_whose_pixels_do_not_fill_it_is_no_picture()
    {
        let image = MapImage { width: 4, height: 4, rgba: vec![0; 10] };
        assert!(MapPicture::build(&image).is_none());
        let image = MapImage { width: 0, height: 4, rgba: Vec::new() };
        assert!(MapPicture::build(&image).is_none());
    }
}
