//! A picture at twice its size, for a map that is looked at from closer than it
//! was painted for. Stretching a picture evenly shows its pixels as blocks and
//! turns a slanted road into stairs, so new pixels are taken along the edges they
//! lie on, and never beyond the colours around them. A picture that is a drawing
//! gets even ground, smooth outlines and steep edges as well.
//!
//! The way of weighing the neighbours is that of the upscaling pass of AMD's
//! `FidelityFX` Super Resolution 1.0, written anew for the processor.

use eframe::egui::{Color32, ColorImage};

mod even_ground;
mod smooth_outlines;
mod steep_edges;

const CHANNELS: usize = 4;

/// A slope shorter than this has no direction.
const FLAT: f32 = 1.0 / 32768.0;

/// How far the weights reach: a soft kernel on even ground, a sharp one on edges.
const SOFT_LOBE: f32 = 0.5;
const SHARP_LOBE: f32 = 0.21;

/// The neighbours that count, as steps from the pixel up and left of the new
/// one. The four around the new pixel come first.
const NEIGHBOURS: [[i32; 2]; 12] =
    [[0, 0], [1, 0], [0, 1], [1, 1], [0, -1], [1, -1], [-1, 0], [2, 0], [-1, 1], [2, 1], [0, 2], [1, 2]];
const AROUND: usize = 4;

/// A rectangle of pixels; it may reach over the sides of its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PixelArea
{
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) width: i32,
    pub(super) height: i32,
}

impl PixelArea
{
    /// What of a picture is looked at to paint this part of its double.
    fn looked_at(self) -> Self
    {
        // Half the way back, two neighbours on every side and one for their slope.
        let first = |at: i32| return at.div_euclid(2).saturating_sub(4);
        let sides = |from: i32, length: i32| return from.saturating_add(length).div_euclid(2).saturating_add(4).saturating_sub(first(from));
        return Self { left: first(self.left), top: first(self.top), width: sides(self.left, self.width), height: sides(self.top, self.height) };
    }

    /// The same with `by` more pixels on every side.
    fn grown(self, by: i32) -> Self
    {
        let side = |length: i32| return length.saturating_add(by.saturating_mul(2));
        return Self { left: self.left.saturating_sub(by), top: self.top.saturating_sub(by), width: side(self.width), height: side(self.height) };
    }
}

/// How the brightness changes at a pixel, and how much that looks like an edge.
#[derive(Clone, Copy, Default)]
struct Slope
{
    across: f32,
    down: f32,
    edge: f32,
}

/// A part of a picture, as numbers to reckon with.
pub(super) struct Patch
{
    area: PixelArea,
    /// Width and height of the whole picture that this is a part of.
    whole: [i32; 2],
    colors: Vec<[f32; CHANNELS]>,
}

impl Patch
{
    /// Cut a part out of a picture. What lies over its sides is painted as they are.
    fn cut(picture: &ColorImage, area: PixelArea) -> Self
    {
        let whole = picture.size.map(|side| return i32::try_from(side).unwrap_or(i32::MAX));
        let inside = |at: i32, side: i32| return usize::try_from(at.clamp(0, side.saturating_sub(1).max(0))).unwrap_or(0);
        let mut colors = Vec::with_capacity(count(area));
        for row in steps(area.top, area.height)
        {
            let start = inside(row, whole[1]).saturating_mul(picture.width());
            for column in steps(area.left, area.width)
            {
                let color = picture.pixels.get(start.saturating_add(inside(column, whole[0]))).copied();
                colors.push(color.unwrap_or(Color32::TRANSPARENT).to_array().map(f32::from));
            }
        }
        return Self { area, whole, colors };
    }

    /// A part of a picture that is doubled so many times. Both the part and the
    /// result are in pixels of the enlarged picture.
    pub(super) fn enlarged(picture: &ColorImage, area: PixelArea, times: u32, is_drawing: bool) -> Self
    {
        if is_drawing && times > 0
        {
            return Self::redrawn(picture, area, times);
        }
        // From the part that is wanted back to what it is painted from.
        let mut areas = vec![area];
        for _ in 0..times
        {
            areas.extend(areas.last().map(|area| return area.looked_at()));
        }
        let mut patch = Self::cut(picture, areas.pop().unwrap_or(area));
        while let Some(area) = areas.pop()
        {
            patch = patch.doubled(area);
        }
        return patch;
    }

    /// The same for a drawing. Its outlines are made smooth at twice its size, where
    /// there is room between its pixels, and drawn steep at the last.
    fn redrawn(picture: &ColorImage, area: PixelArea, times: u32) -> Self
    {
        let scale = 2_i32.saturating_pow(times);
        let mut areas = vec![area.grown(steep_edges::margin(scale))];
        for _ in 1..times
        {
            areas.extend(areas.last().map(|area| return area.grown(1).looked_at()));
        }
        let outlined = areas.pop().unwrap_or(area);
        let twice = outlined.grown(smooth_outlines::MARGIN);
        let own = Self::cut(picture, twice.looked_at().grown(even_ground::MARGIN)).calmed();
        let (mut patch, clearness) = own.doubled(twice).smoothed(outlined);
        while let Some(area) = areas.pop()
        {
            patch = patch.doubled(area.grown(1)).settled(area);
        }
        return patch.steepened(area, scale, &clearness);
    }

    /// The colour of a pixel; beyond the patch its sides go on.
    fn color(&self, column: i32, row: i32) -> [f32; CHANNELS]
    {
        return self.colors.get(self.place(column, row)).copied().unwrap_or_default();
    }

    /// The colour at a place between the pixels.
    fn color_at(&self, [across, down]: [f32; 2]) -> [f32; CHANNELS]
    {
        let (left, top) = (across.floor(), down.floor());
        let (beside, below) = (across - left, down - top);
        // cast: allow a place lies on a picture, whose sides an i32 holds
        let (column, row) = (left as i32, top as i32);
        let (next, under) = (column.saturating_add(1), row.saturating_add(1));
        let corners = [
            (self.color(column, row), (1.0 - beside) * (1.0 - below)),
            (self.color(next, row), beside * (1.0 - below)),
            (self.color(column, under), (1.0 - beside) * below),
            (self.color(next, under), beside * below),
        ];
        let mut mean = [0.0_f32; CHANNELS];
        for (color, share) in corners
        {
            mean.iter_mut().zip(color).for_each(|(total, channel)| *total += channel * share);
        }
        return mean;
    }

    /// The same picture at twice its size, in one part. The patch has to hold what
    /// `PixelArea::looked_at` names for it; beyond that its sides go on.
    fn doubled(&self, area: PixelArea) -> Self
    {
        let slopes = self.slopes();
        let whole = self.whole.map(|side| return side.saturating_mul(2));
        let mut colors = Vec::with_capacity(count(area));
        for row in steps(area.top, area.height)
        {
            let (up, below) = halfway(row.clamp(0, whole[1].saturating_sub(1).max(0)));
            for column in steps(area.left, area.width)
            {
                let (left, beside) = halfway(column.clamp(0, whole[0].saturating_sub(1).max(0)));
                colors.push(self.between(&slopes, [left, up], [beside, below]));
            }
        }
        return Self { area, whole, colors };
    }

    /// Without the faint stripes of one pixel that doubling twice leaves along an
    /// edge, which drawing it steep would turn into the teeth of a comb.
    fn settled(&self, area: PixelArea) -> Self
    {
        let mut colors = Vec::with_capacity(count(area));
        for row in steps(area.top, area.height)
        {
            for column in steps(area.left, area.width)
            {
                let mut mean = [0.0_f32; CHANNELS];
                for (down, share_down) in [(-1, 0.25), (0, 0.5), (1, 0.25)]
                {
                    for (across, share) in [(-1, 0.25), (0, 0.5), (1, 0.25)]
                    {
                        let color = self.color(column.saturating_add(across), row.saturating_add(down));
                        mean.iter_mut().zip(color).for_each(|(total, channel)| *total += channel * share * share_down);
                    }
                }
                colors.push(mean);
            }
        }
        return Self { area, whole: self.whole, colors };
    }

    pub(super) fn image(&self) -> ColorImage
    {
        let size = [self.area.width, self.area.height].map(|side| return usize::try_from(side).unwrap_or(0));
        let pixels = self.colors.iter().map(|color| {
            // cast: allow the value is rounded and kept between 0 and 255
            let [red, green, blue, alpha] = color.map(|channel| return channel.round().clamp(0.0, 255.0) as u8);
            return Color32::from_rgba_premultiplied(red, green, blue, alpha);
        });
        return ColorImage { size, pixels: pixels.collect() };
    }

    /// Where a pixel of the picture is kept; the patch's sides go on beyond it.
    fn place(&self, column: i32, row: i32) -> usize
    {
        let within = |at: i32, from: i32, side: i32| return at.saturating_sub(from).clamp(0, side.saturating_sub(1).max(0));
        let (x, y) = (within(column, self.area.left, self.area.width), within(row, self.area.top, self.area.height));
        return usize::try_from(y.saturating_mul(self.area.width).saturating_add(x)).unwrap_or(0);
    }

    fn slopes(&self) -> Vec<Slope>
    {
        let shades: Vec<f32> = self.colors.iter().map(|[red, green, blue, _]| return (red * 0.5 + green + blue * 0.5) / 510.0).collect();
        let shade = |column: i32, row: i32| return shades.get(self.place(column, row)).copied().unwrap_or(0.0);
        let mut slopes = Vec::with_capacity(shades.len());
        for row in steps(self.area.top, self.area.height)
        {
            for column in steps(self.area.left, self.area.width)
            {
                let middle = shade(column, row);
                let (across, sharp_across) = change([shade(column.saturating_sub(1), row), middle, shade(column.saturating_add(1), row)]);
                let (down, sharp_down) = change([shade(column, row.saturating_sub(1)), middle, shade(column, row.saturating_add(1))]);
                slopes.push(Slope { across, down, edge: sharp_across + sharp_down });
            }
        }
        return slopes;
    }

    /// The colour of a new pixel, `beside` and `below` of the way from the pixel
    /// at `corner` to the next ones.
    fn between(&self, slopes: &[Slope], [left, up]: [i32; 2], [beside, below]: [f32; 2]) -> [f32; CHANNELS]
    {
        let shares = [(1.0 - beside) * (1.0 - below), beside * (1.0 - below), (1.0 - beside) * below, beside * below];
        let places = NEIGHBOURS.map(|[across, down]| return self.place(left.saturating_add(across), up.saturating_add(down)));
        let mut slope = Slope::default();
        for (place, share) in places.iter().zip(shares)
        {
            let Slope { across, down, edge } = slopes.get(*place).copied().unwrap_or_default();
            slope.across += across * share;
            slope.down += down * share;
            slope.edge += edge * share;
        }
        let kernel = Kernel::along(slope);
        let (mut sum, mut weights) = ([0.0_f32; CHANNELS], 0.0_f32);
        let (mut least, mut most) = ([f32::MAX; CHANNELS], [f32::MIN; CHANNELS]);
        for (index, (place, [across, down])) in places.iter().zip(NEIGHBOURS).enumerate()
        {
            let color = self.colors.get(*place).copied().unwrap_or_default();
            // cast: allow a step to a neighbour is at most two
            let weight = kernel.weight(across as f32 - beside, down as f32 - below);
            weights += weight;
            for (total, channel) in sum.iter_mut().zip(color)
            {
                *total += channel * weight;
            }
            if index < AROUND
            {
                least = pairwise(least, color, f32::min);
                most = pairwise(most, color, f32::max);
            }
        }
        return pairwise(pairwise(sum.map(|total| return total / weights), least, f32::max), most, f32::min);
    }
}

/// How much each neighbour counts, by where it lies: far along an edge, little
/// across it.
struct Kernel
{
    /// The direction in which the brightness changes most.
    toward: [f32; 2],
    stretch: [f32; 2],
    lobe: f32,
}

impl Kernel
{
    fn along(slope: Slope) -> Self
    {
        let length = slope.across.hypot(slope.down);
        let toward = if length * length < FLAT { [1.0, 0.0] } else { [slope.across / length, slope.down / length] };
        let edge = (slope.edge * 0.5).powi(2);
        let slant = 1.0 / toward[0].abs().max(toward[1].abs());
        return Self {
            toward,
            stretch: [1.0 + (slant - 1.0) * edge, 1.0 - 0.5 * edge],
            lobe: SOFT_LOBE + (SHARP_LOBE - SOFT_LOBE) * edge,
        };
    }

    /// A polynomial that looks like a Lanczos window and costs no sine.
    fn weight(&self, across: f32, down: f32) -> f32
    {
        let [x, y] = self.toward;
        let turned = [(across * x + down * y) * self.stretch[0], (down * x - across * y) * self.stretch[1]];
        let far = (turned[0].powi(2) + turned[1].powi(2)).min(1.0 / self.lobe);
        let wide = (0.4 * far - 1.0).powi(2) * 1.5625 - 0.5625;
        return wide * (self.lobe * far - 1.0).powi(2);
    }
}

/// How brightness goes over three pixels in a row, and how clearly it is one
/// step: 1 for an edge, 0 for a lone pixel or even ground.
fn change([before, middle, after]: [f32; 3]) -> (f32, f32)
{
    let whole = after - before;
    let steepest = (after - middle).abs().max((middle - before).abs());
    let clear = if steepest < f32::EPSILON { 0.0 } else { (whole.abs() / steepest).min(1.0) };
    return (whole, clear * clear);
}

/// Where a pixel of the doubled picture lies in the first one: the pixel before
/// it, and how much of the way to the next.
fn halfway(at: i32) -> (i32, f32)
{
    let half = at.div_euclid(2);
    return if at.rem_euclid(2) == 0 { (half.saturating_sub(1), 0.75) } else { (half, 0.25) };
}

fn pairwise(one: [f32; CHANNELS], other: [f32; CHANNELS], choose: fn(f32, f32) -> f32) -> [f32; CHANNELS]
{
    let ([red, green, blue, alpha], [red_too, green_too, blue_too, alpha_too]) = (one, other);
    return [choose(red, red_too), choose(green, green_too), choose(blue, blue_too), choose(alpha, alpha_too)];
}

fn steps(from: i32, length: i32) -> std::ops::Range<i32>
{
    return from..from.saturating_add(length);
}

fn count(area: PixelArea) -> usize
{
    return usize::try_from(area.width.saturating_mul(area.height)).unwrap_or(0);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn painted(side: usize, color: impl Fn(usize, usize) -> Color32) -> ColorImage
    {
        let pixels = (0..side).flat_map(|row| return (0..side).map(move |column| return (column, row))).map(|(column, row)| return color(column, row));
        return ColorImage { size: [side, side], pixels: pixels.collect() };
    }

    fn doubled(picture: &ColorImage, area: PixelArea) -> ColorImage
    {
        return Patch::cut(picture, area.looked_at()).doubled(area).image();
    }

    const ALL: PixelArea = PixelArea { left: 0, top: 0, width: 32, height: 32 };

    #[test]
    fn even_ground_stays_as_it_is()
    {
        let sea = Color32::from_rgb(40, 90, 160);
        let twice = doubled(&painted(16, |_, _| return sea), ALL);
        assert_eq!(twice.size, [32, 32]);
        assert!(twice.pixels.iter().all(|pixel| return *pixel == sea));
    }

    #[test]
    fn a_step_stays_steep_and_no_colour_is_made_up()
    {
        let (dark, light) = (Color32::from_gray(20), Color32::from_gray(200));
        let twice = doubled(&painted(16, |column, _| return if column < 8 { dark } else { light }), ALL);
        let row: Vec<u8> = twice.pixels.iter().skip(32 * 16).take(32).map(|pixel| return pixel.r()).collect();
        assert!(row.iter().all(|shade| return (20..=200).contains(shade)), "{row:?}");
        assert!(row.windows(2).all(|pair| return pair.first() <= pair.last()), "{row:?}");
        assert_eq!(row.iter().filter(|shade| return **shade != 20 && **shade != 200).count(), 2, "{row:?}");
    }

    #[test]
    fn a_slanted_edge_gets_no_stairs()
    {
        // Light below the diagonal. Along it, every new pixel should look alike.
        let picture = painted(16, |column, row| match column.cmp(&row)
        {
            std::cmp::Ordering::Less => return Color32::WHITE,
            std::cmp::Ordering::Equal => return Color32::from_gray(128),
            std::cmp::Ordering::Greater => return Color32::BLACK,
        });
        let twice = doubled(&picture, ALL);
        let along: Vec<u8> = (8..24).filter_map(|at| return twice.pixels.get(at * 32 + at)).map(|pixel| return pixel.r()).collect();
        let (least, most) = (along.iter().min().expect("a pixel"), along.iter().max().expect("a pixel"));
        assert!(most.abs_diff(*least) <= 4, "{along:?}");
    }

    #[test]
    fn a_part_looks_as_it_does_in_the_whole()
    {
        let picture = painted(24, |column, row| {
            let shade = u8::try_from((column * 37 + row * 91 + column * row * 5) % 256).unwrap_or(0);
            return Color32::from_rgb(shade, shade / 2, 255 - shade);
        });
        for (times, is_drawing) in [(1, false), (2, false), (1, true), (2, true), (3, true)]
        {
            let side = 24 * 2_usize.pow(times);
            let all = i32::try_from(side).expect("a size");
            let whole = Patch::enlarged(&picture, PixelArea { left: 0, top: 0, width: all, height: all }, times, is_drawing).image();
            let cut = Patch::enlarged(&picture, PixelArea { left: 17, top: 9, width: 12, height: 20 }, times, is_drawing).image();
            for (index, pixel) in cut.pixels.iter().enumerate()
            {
                let (column, row) = (17 + index % 12, 9 + index / 12);
                assert_eq!(whole.pixels.get(row * side + column), Some(pixel), "{times} {is_drawing}: {column} {row}");
            }
        }
    }

    #[test]
    fn what_lies_over_the_sides_is_painted_as_they_are()
    {
        let picture = painted(8, |column, _| return Color32::from_gray(u8::try_from(column * 30).unwrap_or(0)));
        let over = doubled(&picture, PixelArea { left: -1, top: -1, width: 18, height: 18 });
        assert_eq!(over.pixels.first(), over.pixels.get(19), "the corner goes on");
        assert_eq!(over.pixels.last(), over.pixels.get(18 * 17 - 2));
    }
}
