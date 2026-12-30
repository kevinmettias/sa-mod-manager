//! A picture that takes little memory. A map is ground of a few colours, so each small
//! square of it holds the colours it has, and for every pixel which of them it is. No
//! colour is changed, and a pixel is still looked up where it is: nothing has to be
//! unpacked first.

use eframe::egui::{Color32, ColorImage};
use super::map_enlarged::PixelArea;

/// The side of one square, in pixels.
const SIDE: usize = 32;
const PIXELS: usize = SIDE * SIDE;

/// Something that has a colour at every pixel.
pub(super) trait Pixels
{
    fn size(&self) -> [usize; 2];
    fn color(&self, column: usize, row: usize) -> Option<Color32>;
}

impl Pixels for ColorImage
{
    fn size(&self) -> [usize; 2]
    {
        return self.size;
    }

    fn color(&self, column: usize, row: usize) -> Option<Color32>
    {
        return self.pixels.get(row.checked_mul(self.width())?.checked_add(column)?).copied();
    }
}

enum Square
{
    Even(Color32),
    /// Up to 256 colours, and the place of each pixel's own among them.
    Few { colors: Box<[Color32]>, places: Box<[u8]> },
    Many(Box<[Color32]>),
}

impl Square
{
    fn of(pixels: &[Color32]) -> Self
    {
        let mut colors: Vec<Color32> = Vec::new();
        let mut places = Vec::with_capacity(PIXELS);
        let mut last: Option<(Color32, u8)> = None;
        for pixel in pixels
        {
            // Beside a pixel is mostly another one of the same colour.
            let known = last.filter(|(color, _)| return color == pixel).map(|(_, place)| return place);
            let place = known.or_else(|| {
                let at = colors.iter().position(|color| return color == pixel).unwrap_or_else(|| {
                    colors.push(*pixel);
                    return colors.len().saturating_sub(1);
                });
                return u8::try_from(at).ok();
            });
            let Some(place) = place else
            {
                return Self::Many(pixels.into());
            };
            places.push(place);
            last = Some((*pixel, place));
        }
        return match colors.as_slice()
        {
            [color] => Self::Even(*color),
            _ => Self::Few { colors: colors.into(), places: places.into() },
        };
    }

    fn color(&self, at: usize) -> Option<Color32>
    {
        return match self
        {
            Self::Even(color) => Some(*color),
            Self::Few { colors, places } => colors.get(usize::from(*places.get(at)?)).copied(),
            Self::Many(pixels) => pixels.get(at).copied(),
        };
    }

    /// Some pixels one after the other, which are all in one row of the square.
    fn append_to(&self, line: &mut Vec<Color32>, from: usize, count: usize)
    {
        let within = from..from.saturating_add(count);
        match self
        {
            Self::Even(color) => line.extend(std::iter::repeat_n(*color, count)),
            Self::Few { colors, places } =>
            {
                let places = places.get(within).unwrap_or_default();
                line.extend(places.iter().map(|place| return colors.get(usize::from(*place)).copied().unwrap_or_default()));
            }
            Self::Many(pixels) => line.extend_from_slice(pixels.get(within).unwrap_or_default()),
        }
    }
}

pub(super) struct PackedPicture
{
    size: [usize; 2],
    /// How many squares lie beside each other.
    across: usize,
    /// Row by row. The last ones go on over the sides with the colours that are there.
    squares: Vec<Square>,
}

impl PackedPicture
{
    pub(super) fn of(picture: &ColorImage) -> Self
    {
        let [width, height] = picture.size;
        let (across, down) = (width.div_ceil(SIDE), height.div_ceil(SIDE));
        // Half the processors at most: a map is read while a game may be running beside it.
        let threads = std::thread::available_parallelism().map_or(1, usize::from).div_ceil(2).min(down.max(1));
        let rows: Vec<usize> = (0..down).collect();
        let squares = std::thread::scope(|scope| {
            let parts = rows.chunks(down.div_ceil(threads).max(1)).map(|rows| {
                return scope.spawn(move || {
                    let places = rows.iter().flat_map(|row| return (0..across).map(move |column| return (column, *row)));
                    return places.map(|(column, row)| return Square::of(&pixels_of(picture, column, row))).collect::<Vec<Square>>();
                });
            });
            let parts: Vec<_> = parts.collect();
            return parts.into_iter().flat_map(|part| return part.join().unwrap_or_default()).collect();
        });
        return Self { size: picture.size, across, squares };
    }

    pub(super) fn width(&self) -> usize
    {
        return self.size[0];
    }

    pub(super) fn height(&self) -> usize
    {
        return self.size[1];
    }

    /// All of it as it was.
    pub(super) fn whole(&self) -> ColorImage
    {
        let side = |length: usize| return i32::try_from(length).unwrap_or(i32::MAX);
        return self.part(PixelArea { left: 0, top: 0, width: side(self.width()), height: side(self.height()) });
    }

    /// A part of it. What lies over its sides is as they are.
    pub(super) fn part(&self, area: PixelArea) -> ColorImage
    {
        let size = [area.width, area.height].map(|side| return usize::try_from(side).unwrap_or(0));
        let mut pixels = Vec::with_capacity(size[0].saturating_mul(size[1]));
        for row in (0..area.height).map(|down| return area.top.saturating_add(down))
        {
            let row = usize::try_from(row).unwrap_or(0).min(self.height().saturating_sub(1));
            self.append_row(&mut pixels, area.left, row, size[0]);
        }
        return ColorImage { size, pixels };
    }

    fn append_row(&self, line: &mut Vec<Color32>, left: i32, row: usize, width: usize)
    {
        let before = usize::try_from(left.saturating_neg()).unwrap_or(0).min(width);
        let end = line.len().saturating_add(width);
        let mut column = usize::try_from(left).unwrap_or(0);
        line.extend(std::iter::repeat_n(self.color(0, row).unwrap_or_default(), before));
        while line.len() < end && column < self.width()
        {
            let within = column % SIDE;
            let count = SIDE.saturating_sub(within).min(self.width().saturating_sub(column)).min(end.saturating_sub(line.len()));
            let Some(square) = self.square(column, row) else
            {
                break;
            };
            square.append_to(line, (row % SIDE).saturating_mul(SIDE).saturating_add(within), count);
            column = column.saturating_add(count);
        }
        line.resize(end, self.color(self.width().saturating_sub(1), row).unwrap_or_default());
    }

    fn square(&self, column: usize, row: usize) -> Option<&Square>
    {
        return self.squares.get((row / SIDE).checked_mul(self.across)?.checked_add(column / SIDE)?);
    }
}

impl Pixels for PackedPicture
{
    fn size(&self) -> [usize; 2]
    {
        return self.size;
    }

    fn color(&self, column: usize, row: usize) -> Option<Color32>
    {
        let is_inside = column < self.width() && row < self.height();
        let at = (row % SIDE).saturating_mul(SIDE).saturating_add(column % SIDE);
        return self.square(column, row).filter(|_| return is_inside)?.color(at);
    }
}

/// The pixels of one square of a picture.
fn pixels_of(picture: &ColorImage, column: usize, row: usize) -> Vec<Color32>
{
    let [left, top] = [column, row].map(|at| return at.saturating_mul(SIDE));
    let mut pixels = Vec::with_capacity(PIXELS);
    for row in (0..SIDE).map(|down| return top.saturating_add(down).min(picture.height().saturating_sub(1)))
    {
        let start = row.saturating_mul(picture.width());
        let end = left.saturating_add(SIDE).min(picture.width());
        let line = picture.pixels.get(start.saturating_add(left)..start.saturating_add(end)).unwrap_or_default();
        pixels.extend_from_slice(line);
        pixels.extend(std::iter::repeat_n(line.last().copied().unwrap_or_default(), SIDE.saturating_sub(line.len())));
    }
    return pixels;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Even ground at the left, a few colours in the middle and one for every pixel at the right.
    fn ground_road_and_photo() -> ColorImage
    {
        let shade = |at: usize| return u8::try_from(at % 251).unwrap_or(0);
        let color = |column: usize, row: usize| match column
        {
            0..40 => Color32::from_rgb(20, 60, 90),
            40..70 => Color32::from_gray(shade(row % 7)),
            _ => Color32::from_rgb(shade(column), shade(row), shade(column.saturating_mul(row))),
        };
        let pixels = (0..75).flat_map(|row| return (0..110).map(move |column| return color(column, row))).collect();
        return ColorImage { size: [110, 75], pixels };
    }

    #[test]
    fn a_packed_picture_has_every_pixel_as_it_was()
    {
        let picture = ground_road_and_photo();
        let packed = PackedPicture::of(&picture);
        assert_eq!(packed.whole(), picture);
        let kinds = |is_kind: fn(&Square) -> bool| return packed.squares.iter().filter(|square| return is_kind(square)).count();
        assert_eq!(kinds(|square| return matches!(square, Square::Even(_))), 3);
        assert_eq!(kinds(|square| return matches!(square, Square::Few { .. })), 4, "the last one has only 154 pixels of its own");
        for (column, row) in [(0, 0), (39, 31), (40, 32), (69, 74), (109, 74)]
        {
            assert_eq!(packed.color(column, row), Pixels::color(&picture, column, row));
        }
        assert_eq!((packed.color(110, 0), packed.color(0, 75)), (None, None));
    }

    #[test]
    fn a_part_goes_on_over_the_sides_as_they_are()
    {
        let picture = ground_road_and_photo();
        let packed = PackedPicture::of(&picture);
        for area in [
            PixelArea { left: -3, top: -2, width: 50, height: 40 },
            PixelArea { left: 61, top: 30, width: 60, height: 60 },
            PixelArea { left: -5, top: -5, width: 130, height: 90 },
        ]
        {
            let part = packed.part(area);
            assert_eq!(part.size, [area.width, area.height].map(|side| return usize::try_from(side).unwrap_or(0)));
            let inside = |at: i32, side: usize| return usize::try_from(at).unwrap_or(0).min(side.saturating_sub(1));
            let mut pixels = part.pixels.iter();
            for (row, column) in (0..area.height).flat_map(|row| return (0..area.width).map(move |column| return (row, column)))
            {
                let at = (inside(area.left.saturating_add(column), 110), inside(area.top.saturating_add(row), 75));
                assert_eq!(pixels.next().copied(), Pixels::color(&picture, at.0, at.1), "{at:?}");
            }
        }
    }

    #[test]
    fn a_picture_without_pixels_is_none()
    {
        let packed = PackedPicture::of(&ColorImage::default());
        assert_eq!((packed.width(), packed.height(), packed.squares.len()), (0, 0, 0));
        assert_eq!(packed.whole().pixels.len(), 0);
    }
}
