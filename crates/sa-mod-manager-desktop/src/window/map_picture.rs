//! The map picture in several sizes. Drawing picks the size that matches the
//! zoom, so a map shown small is averaged down instead of dropping pixels, one
//! seen from close by is enlarged along its edges, and only the tiles in sight
//! become textures. A game that has its map as shapes gets it painted from these
//! at every size, and then nothing has to be enlarged.

use eframe::egui::{Color32, ColorImage};
use super::coast::{Coast, LONGEST_SIDE};
use super::land_area::LandGrid;
use super::map_enlarged::{Patch, PixelArea};
use super::packed_picture::PackedPicture;
use crate::capabilities::world_map::MapImage;
use crate::capabilities::world_map::drawing::{MapDrawing, PlacedDrawing};
use crate::capabilities::world_map::satellite::{Pyramid, Satellite, TilePlace};
use self::photo::Photo;
use std::sync::OnceLock;

pub(crate) use self::whole_picture::WholeRows;

mod drawn;
mod ground_color;
mod photo;
mod tiles_at_hand;
mod whole_picture;

/// The side of one square tile, in picture pixels. With its border it is 512, which
/// fills a block of graphics memory; two more would take a block of twice the size.
pub(crate) const TILE_SIDE: usize = 510;

/// The levels before the picture's own size, each twice as large as the next.
pub(crate) const ENLARGED_LEVELS: usize = Pyramid::BASE_LEVEL;

/// A drawing is painted up to thirty-two times its own size.
const ENLARGED_DRAWN_LEVELS: usize = 5;

/// How many of them a picture has that is only pixels. More would show nothing new.
const ENLARGED_PIXEL_LEVELS: usize = 3;

/// Screen points one picture pixel may cover at the closest zoom, where the map is
/// only pixels and where it is shapes.
const CLOSEST_PIXEL: f32 = 8.0;
const CLOSEST_DRAWN_PIXEL: f32 = 24.0;

/// Keep the same camera reach while reserving three more doublings of detail
/// for physical screen pixels. A 2x display can use six of those eight samples.
fn closest_photo_pixel(finest: usize) -> f32
{
    let enlarged = (finest..ENLARGED_LEVELS).fold(3.0_f32 / 8.0, |points, _| return points * 2.0);
    return enlarged.max(CLOSEST_DRAWN_PIXEL);
}

/// A picture is a drawing when this share of its pixels looks like those beside
/// and below them. An aerial view has a texture everywhere.
const DRAWN_SHARE: f32 = 0.75;
/// What differs by no more than this does.
const DRAWN_ALIKE: u8 = 8;
/// Every so many pixels one is looked at for that.
const DRAWN_STRIDE: usize = 7;

/// Halving stops once the longer side is this short.
const SMALLEST_SIDE: usize = TILE_SIDE;

/// In how many parts the rim is told along each side.
const RIM_PARTS: usize = 32;

/// What differs more than this from the edge's colour is land, and ends where
/// the picture does.
const RIM_REACH: u8 = 30;

/// Bytes of one RGBA pixel.
const PIXEL_BYTES: usize = 4;

/// The colours along the four sides of a picture, each from left to right or
/// from top to bottom, with both corners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Rim
{
    pub(crate) top: Vec<Color32>,
    pub(crate) bottom: Vec<Color32>,
    pub(crate) left: Vec<Color32>,
    pub(crate) right: Vec<Color32>,
}

pub(crate) struct MapPicture
{
    /// The picture's own size first, each next one half as large. They come after
    /// the enlarged levels.
    levels: Vec<PackedPicture>,
    /// What most of the picture's edge looks like: the sea around an island.
    edge: Option<Color32>,
    /// Where the land ends, once somebody asked. None where no colour is the sea.
    coast: OnceLock<Option<Coast>>,
    /// How the sides look where they are not quite of that colour.
    rim: Option<Rim>,
    /// It is made of flat colours, whose edges can be drawn steep at every size.
    is_drawing: bool,
    /// The same map as shapes, in the pixels of the first level.
    drawing: Option<PlacedDrawing>,
    /// The picture as it was without them. It is what is enlarged under them: their
    /// own blurred pixels would show beside their edges.
    ground: Option<PackedPicture>,
    /// The world itself in the place of all of this, seen from above.
    photo: Option<Photo>,
    /// Every pixel is solid: what lies under the picture never shows through it, so the sea
    /// need not be painted beneath the tiles.
    is_opaque: bool,
}

impl MapPicture
{
    /// A map that the game has as pixels only.
    #[cfg(test)]
    pub(crate) fn build(image: &MapImage) -> Option<Self>
    {
        return Self::build_drawn(image, None);
    }

    /// Every size of a decoded image; `None` for one without pixels. The same map as
    /// shapes, in the pixels of the image, is painted over it, and the image is left
    /// where they have nothing, as on the open sea.
    pub(crate) fn build_drawn(image: &MapImage, drawing: Option<MapDrawing>) -> Option<Self>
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
                [red, green, blue, alpha] => solid_part([red, green, blue], alpha),
                _ => Color32::TRANSPARENT,
            })
            .collect();
        return Some(Self::of_pixels(ColorImage { size: [width, height], pixels }, drawing));
    }

    /// This picture, which has no shapes yet, with them painted over it.
    pub(crate) fn with_drawing(&self, drawing: MapDrawing) -> Self
    {
        let pixels = self.ground.as_ref().or(self.levels.first()).map(PackedPicture::whole).unwrap_or_default();
        return Self::of_pixels(pixels, Some(drawing));
    }

    fn of_pixels(mut first: ColorImage, drawing: Option<MapDrawing>) -> Self
    {
        let is_drawing = drawn_share(&first) >= DRAWN_SHARE;
        let drawing = drawing.map(PlacedDrawing::new);
        let ground = drawing.as_ref().map(|drawing| {
            let ground = PackedPicture::of(&first);
            drawn::paint_over(&mut first, drawing);
            return ground;
        });
        let is_opaque = first.pixels.iter().all(|pixel| return pixel.a() == u8::MAX);
        let mut levels = vec![PackedPicture::of(&first)];
        let mut smallest = first;
        while smallest.width().max(smallest.height()) > SMALLEST_SIDE
        {
            smallest = halved(&smallest);
            levels.push(PackedPicture::of(&smallest));
        }
        let edge = edge_color(&smallest);
        let rim = edge.and_then(|edge| return rim_of(&smallest, edge));
        return Self { levels, edge, coast: OnceLock::new(), rim, is_drawing, drawing, ground, photo: None, is_opaque };
    }

    /// The world of a game seen from above, once it is painted. It is as large as the map's
    /// own picture, so everything on that lies in the same place on this.
    pub(crate) fn of_satellite(satellite: Satellite) -> Result<Self, String>
    {
        let photo = Photo::of(satellite)?;
        let edge = edge_color(photo.whole());
        let rim = edge.and_then(|edge| return rim_of(photo.whole(), edge));
        return Ok(Self { levels: Vec::new(), edge, coast: OnceLock::new(), rim, is_drawing: false, drawing: None, ground: None, photo: Some(photo), is_opaque: true });
    }

    /// Give back the memory that is only needed while somebody looks at it closely.
    pub(crate) fn rest(&self)
    {
        if let Some(photo) = &self.photo
        {
            photo.rest();
        }
    }

    /// The colour that goes on around the picture.
    pub(crate) fn edge(&self) -> Option<Color32>
    {
        return self.edge;
    }

    /// Whether every pixel of it is solid: the sea behind its tiles never shows.
    pub(crate) fn is_opaque(&self) -> bool
    {
        return self.is_opaque;
    }

    /// Where the land ends on this picture. The first time it takes a moment.
    pub(crate) fn coast(&self) -> Option<&Coast>
    {
        let find = || {
            let level = self.levels.iter().find(|level| return level.width().max(level.height()) <= LONGEST_SIDE)?;
            return Coast::find(&level.whole(), self.edge?);
        };
        return self.coast.get_or_init(find).as_ref();
    }

    /// Which cells of it are land, and whether water counts too because no colour is the sea.
    pub(super) fn land_grid(&self) -> Option<(LandGrid, bool)>
    {
        let level = self.levels.iter().find(|level| return level.width().max(level.height()) <= LONGEST_SIDE)?;
        return Some((LandGrid::of(&level.whole(), self.edge), self.edge.is_none()));
    }

    /// What has to go over into that colour around the picture; none when the
    /// sides have it already.
    pub(crate) fn rim(&self) -> Option<&Rim>
    {
        return self.rim.as_ref();
    }

    /// Width and height of the full-size picture.
    pub(crate) fn size(&self) -> [usize; 2]
    {
        if let Some(photo) = &self.photo
        {
            return photo.pyramid().level_size(ENLARGED_LEVELS);
        }
        return self.levels.first().map_or([1, 1], |level| return [level.width(), level.height()]);
    }

    /// The largest level this picture has something to show on.
    pub(crate) fn finest(&self) -> usize
    {
        if let Some(photo) = &self.photo
        {
            return photo.finest();
        }
        let enlarged = if self.drawing.is_some() { ENLARGED_DRAWN_LEVELS } else { ENLARGED_PIXEL_LEVELS };
        return ENLARGED_LEVELS.saturating_sub(enlarged);
    }

    /// How many screen points one picture pixel may cover at the closest zoom.
    pub(crate) fn closest_pixel(&self) -> f32
    {
        if let Some(photo) = &self.photo
        {
            return closest_photo_pixel(photo.finest());
        }
        return if self.drawing.is_some() { CLOSEST_DRAWN_PIXEL } else { CLOSEST_PIXEL };
    }

    /// The smallest level that still has a pixel for every pixel on screen,
    /// where `shown` is how many screen pixels one picture pixel covers.
    pub(crate) fn level_for(&self, shown: f32) -> usize
    {
        return Self::level_for_scale(shown, self.finest(), self.coarsest());
    }

    fn level_for_scale(shown: f32, mut level: usize, coarsest: usize) -> usize
    {
        let mut covered = (level..ENLARGED_LEVELS).fold(shown * 2.0, |covered, _| return covered / 2.0);
        while covered <= 1.0 && level < coarsest
        {
            level = level.saturating_add(1);
            covered *= 2.0;
        }
        return level;
    }

    /// All of it in the smallest level.
    pub(crate) fn smallest(&self) -> Option<ColorImage>
    {
        if let Some(photo) = &self.photo
        {
            return Some(photo.whole().clone());
        }
        return self.levels.last().map(PackedPicture::whole);
    }

    /// The smallest level, which is one tile or little more.
    pub(crate) fn coarsest(&self) -> usize
    {
        if let Some(photo) = &self.photo
        {
            return photo.pyramid().coarsest();
        }
        return self.levels.len().saturating_add(ENLARGED_LEVELS).saturating_sub(1);
    }

    pub(crate) fn level_size(&self, level: usize) -> [usize; 2]
    {
        if let Some(photo) = &self.photo
        {
            return photo.pyramid().level_size(level);
        }
        let Some(stored) = level.checked_sub(ENLARGED_LEVELS) else
        {
            return (level..ENLARGED_LEVELS).fold(self.size(), |size, _| return size.map(|side| return side.saturating_mul(2)));
        };
        return self.levels.get(stored).map_or([1, 1], |picture| return [picture.width(), picture.height()]);
    }

    /// Whether the tiles of a level have to be painted or read first, which takes too
    /// long to be done between two frames.
    pub(crate) fn is_made_beside(&self, level: usize) -> bool
    {
        return level < if self.photo.is_some() { self.coarsest() } else { ENLARGED_LEVELS };
    }

    /// Whether reading a stored tile of this level can take long enough to hold a frame: a
    /// picture of the world that was painted already keeps its tiles in files, one image
    /// each, and each is read when it is shown. The coarsest one is kept in memory.
    pub(crate) fn reads_tile_beside(&self, level: usize) -> bool
    {
        return self.photo.is_some() && level != self.coarsest();
    }

    pub(crate) fn detail_failed(&self) -> bool
    {
        return self.photo.as_ref().is_some_and(Photo::is_blunt);
    }

    /// The finest level that is quickly there while a finer tile is painted, for a picture
    /// whose finer ones take long.
    pub(crate) fn ready_level(&self) -> Option<usize>
    {
        return self.photo.as_ref().map(Photo::ready_level);
    }

    pub(crate) fn has_saved_tile(&self, (level, column, row): (usize, usize, usize)) -> bool
    {
        return self.photo.as_ref().is_some_and(|photo| return photo.has_saved_tile(TilePlace { level, column, row }));
    }

    pub(crate) fn saved_tile(&self, (level, column, row): (usize, usize, usize)) -> Option<([usize; 2], ColorImage)>
    {
        return self.photo.as_ref()?.saved_tile(TilePlace { level, column, row });
    }

    pub(crate) fn tile_ahead(&self, (level, column, row): (usize, usize, usize)) -> Option<([usize; 2], ColorImage)>
    {
        return self.photo.as_ref()?.ahead(TilePlace { level, column, row });
    }

    /// One tile with a one-pixel border taken from its neighbours, so linear
    /// filtering leaves no seam between two tiles. Returns the tile's own width
    /// and height, without the border, beside the pixels.
    pub(crate) fn tile(&self, level: usize, column: usize, row: usize) -> Option<([usize; 2], ColorImage)>
    {
        if let Some(photo) = &self.photo
        {
            return photo.tile(TilePlace { level, column, row });
        }
        if level > self.coarsest()
        {
            return None;
        }
        let whole = self.level_size(level);
        let left = column.checked_mul(TILE_SIDE)?;
        let top = row.checked_mul(TILE_SIDE)?;
        let width = whole[0].checked_sub(left)?.min(TILE_SIDE);
        let height = whole[1].checked_sub(top)?.min(TILE_SIDE);
        if width == 0 || height == 0
        {
            return None;
        }
        let side = |length: usize| return i32::try_from(length).ok();
        let bordered = PixelArea {
            left: side(left)?.checked_sub(1)?,
            top: side(top)?.checked_sub(1)?,
            width: side(width)?.checked_add(2)?,
            height: side(height)?.checked_add(2)?,
        };
        return Some(([width, height], self.piece(level, bordered)?));
    }

    /// A part of any level. What lies over the sides of the map is as they are.
    fn piece(&self, level: usize, area: PixelArea) -> Option<ColorImage>
    {
        return match level.checked_sub(ENLARGED_LEVELS)
        {
            None => self.enlarged(level, area),
            Some(stored) => Some(self.levels.get(stored)?.part(area)),
        };
    }

    /// A part of a level that is larger than the picture itself.
    fn enlarged(&self, level: usize, area: PixelArea) -> Option<ColorImage>
    {
        let times = u32::try_from(ENLARGED_LEVELS.checked_sub(level)?).ok()?;
        let picture = self.ground.as_ref().or_else(|| return self.levels.first())?;
        let pixels = || return Some(Patch::enlarged(picture, area, times, self.is_drawing).image());
        let Some(drawing) = &self.drawing else
        {
            return pixels();
        };
        return drawn::part(drawing, area, times, pixels);
    }
}

/// A pixel as it is reckoned with: a see-through colour counts by the part that is
/// solid, so mixing it with its neighbours leaves no dark seam.
fn solid_part(color: [u8; 3], alpha: u8) -> Color32
{
    let part = |channel: u8| return u8::try_from(u16::from(channel).saturating_mul(u16::from(alpha)).saturating_add(127).div_euclid(255)).unwrap_or(u8::MAX);
    let [red, green, blue] = color.map(part);
    return Color32::from_rgba_premultiplied(red, green, blue, alpha);
}

/// The other way round: the colour and how solid it is.
fn color_and_alpha(pixel: Color32) -> [u8; PIXEL_BYTES]
{
    let [red, green, blue, alpha] = pixel.to_array();
    let solid = u16::from(alpha).max(1);
    let whole = |channel: u8| return u8::try_from(u16::from(channel).saturating_mul(255).saturating_add(solid.div_euclid(2)).div_euclid(solid)).unwrap_or(u8::MAX);
    return [whole(red), whole(green), whole(blue), alpha];
}

/// How much of a picture is ground of one colour: 1 for a sheet of paper.
fn drawn_share(picture: &ColorImage) -> f32
{
    let width = picture.width().max(1);
    let beside = |at: usize| return picture.pixels.get(at.saturating_add(1)).zip(picture.pixels.get(at.saturating_add(width)));
    let (mut alike, mut seen) = (0.0_f32, 0.0_f32);
    for (at, pixel) in picture.pixels.iter().enumerate().step_by(DRAWN_STRIDE)
    {
        if let Some((right, below)) = beside(at)
        {
            alike += if distance(*pixel, *right).max(distance(*pixel, *below)) <= DRAWN_ALIKE { 1.0 } else { 0.0 };
            seen += 1.0;
        }
    }
    return if seen > 0.0 { alike / seen } else { 0.0 };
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

/// The colours along the sides of a picture whose edge is mostly of one colour.
fn rim_of(picture: &ColorImage, edge: Color32) -> Option<Rim>
{
    let ([width, height], [last_column, last_row]) = (picture.size, picture.size.map(|side| return side.saturating_sub(1)));
    let at = |column: usize, row: usize| return picture.pixels.get(row.saturating_mul(width).saturating_add(column)).copied().unwrap_or(edge);
    let along = |length: usize, pixel: &dyn Fn(usize) -> Color32| -> Vec<Color32> {
        let last = length.saturating_sub(1);
        let parts = (0..=RIM_PARTS).map(|part| {
            let middle = part.saturating_mul(last) / RIM_PARTS;
            // A corner belongs to two sides, which have to agree on it.
            let reach = if part == 0 || part == RIM_PARTS { 0 } else { length / RIM_PARTS / 2 };
            let near = middle.saturating_sub(reach)..=middle.saturating_add(reach).min(last);
            let sea = near.map(pixel).filter(|color| return color.is_opaque() && distance(*color, edge) <= RIM_REACH);
            return mean_color(sea).unwrap_or(edge);
        });
        return parts.collect();
    };
    let rim = Rim {
        top: along(width, &|column| return at(column, 0)),
        bottom: along(width, &|column| return at(column, last_row)),
        left: along(height, &|row| return at(0, row)),
        right: along(height, &|row| return at(last_column, row)),
    };
    let is_seen = [&rim.top, &rim.bottom, &rim.left, &rim.right].into_iter().flatten().any(|color| return distance(*color, edge) > 1);
    return is_seen.then_some(rim);
}

/// The largest difference of one channel.
fn distance(one: Color32, other: Color32) -> u8
{
    let channels = one.to_array().into_iter().zip(other.to_array());
    return channels.map(|(one, other)| return one.abs_diff(other)).max().unwrap_or(0);
}

fn mean_color(colors: impl Iterator<Item = Color32>) -> Option<Color32>
{
    let (mut count, mut sums) = (0u32, [0u32; 4]);
    for color in colors
    {
        count = count.saturating_add(1);
        for (sum, channel) in sums.iter_mut().zip(color.to_array())
        {
            *sum = sum.saturating_add(u32::from(channel));
        }
    }
    let [red, green, blue, alpha] = sums.map(|sum| return sum.checked_div(count).and_then(|mean| return u8::try_from(mean).ok()));
    return Some(Color32::from_rgba_premultiplied(red?, green?, blue?, alpha?));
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
        assert_eq!(picture.levels.len(), 4);
        assert_eq!(picture.level_size(picture.finest()), [16384, 8192]);
        assert_eq!(picture.level_size(ENLARGED_LEVELS - 2), [8192, 4096]);
        assert_eq!(picture.level_size(ENLARGED_LEVELS - 1), [4096, 2048]);
        assert_eq!(picture.level_size(ENLARGED_LEVELS), [2048, 1024]);
        assert_eq!(picture.level_size(picture.coarsest()), [256, 128]);
        let smallest = picture.levels.last().expect("a level").whole();
        assert_eq!(smallest.pixels.first().copied(), Some(Color32::BLACK));
        assert_eq!(smallest.pixels.get(255).copied(), Some(Color32::WHITE));
        assert_eq!(smallest.pixels.len(), 256 * 128);
    }

    #[test]
    fn a_picture_is_solid_only_when_no_pixel_shows_through()
    {
        let picture = MapPicture::build(&two_halves(64, 32)).expect("a picture");
        assert!(picture.is_opaque());
        let mut see_through = two_halves(64, 32);
        if let Some(alpha) = see_through.rgba.get_mut(3)
        {
            *alpha = 0;
        }
        assert!(!MapPicture::build(&see_through).expect("a picture").is_opaque());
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
    fn a_sea_that_changes_along_the_sides_goes_on_from_there()
    {
        let side = 64u32;
        // Darker towards the bottom, with land that reaches the right side in the middle.
        let pixel = |column: u32, row: u32| -> [u8; 4] {
            let is_land = column > 50 && (24..40).contains(&row);
            return if is_land { [200, 180, 90, 255] } else { [20, 40, 100 - u8::try_from(row / 2).unwrap_or(0), 255] };
        };
        let rgba = (0..side).flat_map(|row| return (0..side).flat_map(move |column| return pixel(column, row))).collect();
        let picture = MapPicture::build(&MapImage { width: side, height: side, rgba }).expect("a picture");
        let (edge, rim) = (picture.edge().expect("an edge"), picture.rim().expect("a rim"));
        assert_eq!((rim.top.first(), rim.top.last()), (rim.left.first(), rim.right.first()), "two sides agree on their corner");
        assert_eq!((rim.bottom.first(), rim.bottom.last()), (rim.left.last(), rim.right.last()));
        assert!(rim.left.first().map(|color| return color.b()) > rim.left.last().map(|color| return color.b()));
        assert_eq!(rim.right.get(RIM_PARTS / 2), Some(&edge), "land ends where the picture does");

        let plain = MapImage { width: side, height: side, rgba: [20, 40, 100, 255].repeat(64 * 64) };
        assert_eq!(MapPicture::build(&plain).expect("a picture").rim(), None);
    }

    #[test]
    fn satellite_zoom_accounts_for_detail_above_the_base_picture()
    {
        let at = |shown| return MapPicture::level_for_scale(shown, 0, ENLARGED_LEVELS + 3);
        assert_eq!(at(1.0), ENLARGED_LEVELS);
        assert_eq!(at(32.0), ENLARGED_LEVELS - 5);
        assert_eq!(at(32.1), ENLARGED_LEVELS - 6);
        assert_eq!(at(closest_photo_pixel(0)), ENLARGED_LEVELS - 7, "128 samples for 96 screen pixels");
        assert_eq!(at(closest_photo_pixel(0) * 2.0), ENLARGED_LEVELS - 8, "256 samples for 192 screen pixels");
        assert_eq!(closest_photo_pixel(0), 96.0);
        assert_eq!(closest_photo_pixel(1), 48.0);
        assert_eq!(closest_photo_pixel(2), CLOSEST_DRAWN_PIXEL);
        assert_eq!(closest_photo_pixel(ENLARGED_LEVELS), CLOSEST_DRAWN_PIXEL);
    }

    #[test]
    fn the_level_follows_the_zoom()
    {
        let picture = MapPicture::build(&two_halves(2048, 1024)).expect("a picture");
        assert_eq!(picture.level_for(9.0), picture.finest(), "never above the largest");
        assert_eq!(picture.level_for(4.5), ENLARGED_LEVELS - 3);
        assert_eq!(picture.level_for(2.5), ENLARGED_LEVELS - 2);
        assert_eq!(picture.level_for(1.2), ENLARGED_LEVELS - 1, "magnified: twice the size");
        assert_eq!(picture.level_for(1.0), ENLARGED_LEVELS, "the picture as it is");
        assert_eq!(picture.level_for(0.6), ENLARGED_LEVELS, "a halved picture would be stretched");
        assert_eq!(picture.level_for(0.5), ENLARGED_LEVELS + 1);
        assert_eq!(picture.level_for(0.01), picture.coarsest(), "never below the smallest");
    }

    #[test]
    fn tiles_cover_the_picture_and_carry_their_neighbours_edge()
    {
        let picture = MapPicture::build(&two_halves(1100, 700)).expect("a picture");
        let (size, tile) = picture.tile(ENLARGED_LEVELS, 1, 0).expect("the second tile");
        assert_eq!(size, [510, 510]);
        assert_eq!(tile.size, [512, 512]);
        // The border column at the left belongs to the first tile's last column.
        assert_eq!(tile.pixels.first().copied(), Some(Color32::BLACK));
        let (size, _) = picture.tile(ENLARGED_LEVELS, 2, 1).expect("the last tile");
        assert_eq!(size, [1100 - 1020, 700 - 510]);
        assert!(picture.tile(ENLARGED_LEVELS, 3, 0).is_none());
        assert!(picture.tile(picture.coarsest() + 1, 0, 0).is_none());
    }

    #[test]
    fn an_enlarged_tile_shows_the_same_place_as_the_picture()
    {
        let picture = MapPicture::build(&two_halves(1100, 700)).expect("a picture");
        // The halves meet at 550, which is 4400 on the largest level: in its ninth tile.
        let largest = picture.finest();
        let (size, tile) = picture.tile(largest, 8, 2).expect("a tile");
        assert_eq!((size, tile.size), ([510, 510], [512, 512]));
        let row: Vec<Color32> = tile.pixels.iter().skip(512 * 100).take(512).copied().collect();
        let meeting = 1 + 4400 - 8 * 510;
        assert!(row.get(meeting - 6).is_some_and(|pixel| return pixel.r() < 8), "black before the meeting");
        assert!(row.get(meeting + 6).is_some_and(|pixel| return pixel.r() > 247), "white behind it");
        let (size, _) = picture.tile(largest, 17, 10).expect("the last tile");
        assert_eq!(size, [8800 - 17 * 510, 5600 - 10 * 510]);
        assert!(picture.tile(largest, 18, 0).is_none());
        assert_eq!(picture.tile(largest + 1, 0, 0).map(|(size, _)| return size), Some([510, 510]));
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
