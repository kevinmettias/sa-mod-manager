//! Edges as steep as they were drawn. Where two flat colours meet, a picture has a
//! pixel or two between them, and enlarging makes a wide blur of these. The line on
//! which the colours meet can still be told exactly: it is where the blur is half
//! one and half the other. So the blur is walked to both its ends, and drawn anew
//! as one pixel between the colours found there. That holds at every size, as it
//! does for a drawing made of lines.

use super::smooth_outlines::Clearness;
use super::{CHANNELS, Patch, PixelArea, count, steps};

/// How far the ends of an edge are looked for on either side, in pixels of the
/// picture that is enlarged, and in how many steps for each of them.
const REACH: f32 = 1.5;
const STEPS_A_PIXEL: f32 = 4.0;

/// An edge up to the first width, in the same pixels, is drawn steep. From the
/// second on it is a shade that goes over slowly, and stays one.
const EDGE_WIDTH: f32 = 2.4;
const SHADE_WIDTH: f32 = 2.9;

/// Brightness changes less than this over a pixel on even ground.
const LEAST_SLOPE: f32 = 1.2;
/// Two colours that differ by less than the first are left as they are, and those
/// that differ by the second or more are an edge.
const LEAST_CONTRAST: f32 = 6.0;
const FULL_CONTRAST: f32 = 14.0;
/// A pixel where the colour changes by less than the first share of what it changes
/// by at the steepest place lies beside the edge, or between two of them, and keeps
/// its colour. One with the second share or more is a part of it.
const BESIDE: f32 = 0.08;
const PART_OF_IT: f32 = 0.25;
/// A step along the way that brings less than this comes near to the end of it.
const LEVEL: f32 = 0.6;
/// Where so little of the way is left to go, nobody sees the rest.
const LEAST_GOING: f32 = 0.02;

/// How much of an edge's width, from end to end, one new pixel takes of it.
const STEEPNESS: f32 = 0.6;

/// An edge that runs less clearly than the first is left as soft as it is, and one
/// that runs more clearly than the second is drawn steep: where lines meet, nobody
/// can tell which two colours a pixel lies between.
const UNCLEAR: f32 = 0.3;
const CLEAR: f32 = 0.75;

/// The colours that tell an edge; the last channel is how solid a pixel is.
const SEEN_CHANNELS: usize = 3;

/// Where an edge goes at one pixel: the channel that shows it best, and the way
/// on which that gets brighter.
struct Way
{
    channel: usize,
    toward: [f32; 2],
}

/// One end of an edge: its colour, what the first step on the way to it brought, and
/// the most that a step did, as the mean of two: one step alone may be a stair.
struct End
{
    color: [f32; CHANNELS],
    first: f32,
    steepest: f32,
}

/// How far apart the places are at which an edge is looked at.
fn step_length(scale: f32) -> f32
{
    return (scale / STEPS_A_PIXEL).max(0.5);
}

/// How much wider than the drawn part a patch `scale` times enlarged has to be on
/// every side.
pub(super) fn margin(scale: i32) -> i32
{
    return scale.saturating_mul(2).saturating_add(3);
}

impl Patch
{
    /// Draw the edges of a part steep. The patch is `scale` times enlarged, and
    /// `clearness` is that of its edges at twice the size of the picture.
    pub(super) fn steepened(&self, area: PixelArea, scale: i32, clearness: &Clearness) -> Self
    {
        // cast: allow a scale is a handful, and a place far below what an f32 holds exactly
        let place = |at: i32| return (at as f32 + 0.5) * 2.0 / scale as f32 - 0.5;
        let mut colors = Vec::with_capacity(count(area));
        for row in steps(area.top, area.height)
        {
            for column in steps(area.left, area.width)
            {
                let clear = (clearness.at([place(column), place(row)]) - UNCLEAR) / (CLEAR - UNCLEAR);
                let (soft, clear) = (self.color(column, row), clear.clamp(0.0, 1.0));
                let steep = if clear > 0.0 { self.steep_color(column, row, scale) } else { soft };
                colors.push(std::array::from_fn(|channel| {
                    let of = |color: &[f32; CHANNELS]| return color.get(channel).copied().unwrap_or(0.0);
                    return of(&soft) + (of(&steep) - of(&soft)) * clear;
                }));
            }
        }
        return Self { area, whole: self.whole, colors };
    }

    fn steep_color(&self, column: i32, row: i32, scale: i32) -> [f32; CHANNELS]
    {
        let own = self.color(column, row);
        let Some(way) = self.way_at(column, row, scale) else
        {
            return own;
        };
        // cast: allow a scale is a handful, and a place far below what an f32 holds exactly
        let (from, size) = ([column as f32, row as f32], scale as f32);
        let (low, high) = (self.end(from, &way, -1.0, size), self.end(from, &way, 1.0, size));
        let value = |color: &[f32; CHANNELS]| return color.get(way.channel).copied().unwrap_or(0.0);
        let contrast = value(&high.color) - value(&low.color);
        let seen = ((contrast - LEAST_CONTRAST) / (FULL_CONTRAST - LEAST_CONTRAST)).clamp(0.0, 1.0);
        // As wide as it would be if it were as steep everywhere as it is at the most.
        let first = f32::midpoint(low.first, high.first);
        let steepest = low.steepest.max(high.steepest).max(first).max(f32::EPSILON);
        let width = contrast / steepest * step_length(size);
        let within = ((first / steepest - BESIDE) / (PART_OF_IT - BESIDE)).clamp(0.0, 1.0);
        let narrow = ((SHADE_WIDTH - width / size) / (SHADE_WIDTH - EDGE_WIDTH)).clamp(0.0, 1.0);
        let strength = seen * within * narrow;
        if strength <= 0.0
        {
            return own;
        }
        let steep = 1.0 + ((width * STEEPNESS).max(1.0) - 1.0) * strength;
        let part = (0.5 + ((value(&own) - value(&low.color)) / contrast - 0.5) * steep).clamp(0.0, 1.0);
        let mut color = own;
        for ((channel, low), high) in color.iter_mut().zip(low.color).zip(high.color)
        {
            let drawn = low + (high - low) * part;
            // A shade keeps its own colours, which need not lie between its ends.
            *channel += (drawn - *channel) * strength;
        }
        return color;
    }

    /// The way across the edge at a pixel; none on even ground.
    fn way_at(&self, column: i32, row: i32, scale: i32) -> Option<Way>
    {
        let far = scale.div_euclid(2).max(1);
        let color = |across: i32, down: i32| return self.color(column.saturating_add(across.saturating_mul(far)), row.saturating_add(down.saturating_mul(far)));
        // The rows and columns beside it count half, so one odd pixel turns nothing.
        let side = |places: [[i32; 2]; 3]| {
            let [first, middle, last] = places.map(|[across, down]| return color(across, down));
            return std::array::from_fn::<f32, CHANNELS, _>(|channel| {
                let of = |color: &[f32; CHANNELS]| return color.get(channel).copied().unwrap_or(0.0);
                return (of(&first) + 2.0 * of(&middle) + of(&last)) / 4.0;
            });
        };
        let (right, left) = (side([[1, -1], [1, 0], [1, 1]]), side([[-1, -1], [-1, 0], [-1, 1]]));
        let (below, above) = (side([[-1, 1], [0, 1], [1, 1]]), side([[-1, -1], [0, -1], [1, -1]]));
        let across = right.iter().zip(left).map(|(one, other)| return one - other);
        let down = below.iter().zip(above).map(|(one, other)| return one - other);
        let slopes = across.zip(down).take(SEEN_CHANNELS).enumerate();
        let (channel, across, down, slope) =
            slopes.map(|(channel, (across, down))| return (channel, across, down, across.hypot(down))).max_by(|one, other| return one.3.total_cmp(&other.3))?;
        return (slope > LEAST_SLOPE).then(|| return Way { channel, toward: [across / slope, down / slope] });
    }

    /// Walk from a pixel along the way, or against it, while the colour goes on
    /// changing. The walk gets slower as the ground gets even and does not stop at
    /// once: where one pixel went a step further than the next one, their colours
    /// would differ, and the edge between them would have teeth.
    fn end(&self, from: [f32; 2], way: &Way, sign: f32, scale: f32) -> End
    {
        let step = step_length(scale);
        let value = |color: &[f32; CHANNELS]| return color.get(way.channel).copied().unwrap_or(0.0);
        let mut last = self.color_at(from);
        let mut end = End { color: last, first: 0.0, steepest: 0.0 };
        let (mut going, mut away, mut before) = (1.0_f32, step, None);
        while away <= REACH * scale && going > LEAST_GOING
        {
            let next = self.color_at([from[0] + way.toward[0] * sign * away, from[1] + way.toward[1] * sign * away]);
            let gained = (value(&next) - value(&last)) * sign;
            // What turns back belongs to something else.
            going *= (gained / LEVEL).clamp(0.0, 1.0);
            match before
            {
                None => end.first = gained,
                Some(before) => end.steepest = end.steepest.max(f32::midpoint(before, gained * going)),
            }
            before = Some(gained * going);
            for ((channel, next), last) in end.color.iter_mut().zip(next).zip(last)
            {
                *channel += (next - last) * going;
            }
            (last, away) = (next, away + step);
        }
        return end;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::{Color32, ColorImage};

    /// A dark ground with a light line across it, both ends blurred by a pixel.
    fn line(side: i32, middle: f32, half: f32) -> ColorImage
    {
        let size = usize::try_from(side).expect("a size");
        let pixels = (0..side).flat_map(|_| {
            return (0..side).map(|column| {
                // cast: allow a column of a small picture, and a shade between 20 and 200
                let inside = (half + 0.5 - (column as f32 - middle).abs()).clamp(0.0, 1.0);
                return Color32::from_gray((20.0 + 180.0 * inside).round() as u8);
            });
        });
        return ColorImage { size: [size, size], pixels: pixels.collect() };
    }

    fn enlarged(picture: &ColorImage, scale_steps: u32) -> ColorImage
    {
        let scale = 2_i32.pow(scale_steps);
        let side = i32::try_from(picture.width()).expect("a size").saturating_mul(scale);
        return Patch::enlarged(picture, PixelArea { left: 0, top: 0, width: side, height: side }, scale_steps, true).image();
    }

    #[test]
    fn a_blurred_edge_is_one_pixel_wide_at_every_size()
    {
        let picture = line(16, 7.5, 3.0);
        for steps in 1..=3
        {
            let large = enlarged(&picture, steps);
            let row: Vec<u8> = large.pixels.iter().skip(large.width() * large.height() / 2).take(large.width()).map(|pixel| return pixel.r()).collect();
            let between = row.iter().filter(|shade| return (30..=190).contains(*shade)).count();
            assert!(between <= 4, "{steps}: at most two pixels on each side, {row:?}");
            // The line keeps its width: six pixels of the picture.
            let light = row.iter().filter(|shade| return **shade > 110).count();
            assert!(light.abs_diff(6 * 2_usize.pow(steps)) <= 1, "{steps}: {light} light pixels");
        }
    }

    /// Texture compression leaves other faint shades beside an edge in every row. The
    /// edge between a house and a street has to stay a smooth line all the same.
    #[test]
    fn an_edge_beside_uneven_ground_has_no_teeth()
    {
        // A pixel of an enlarged picture that sticks out of the one above and below it.
        let teeth = |large: &ColorImage| {
            let shade = |at: usize| return large.pixels.get(at).map_or(0, |pixel| return i32::from(pixel.r()));
            let inner = large.width()..large.pixels.len().saturating_sub(large.width());
            return inner.filter(|at| {
                let [above, own, below] = [at - large.width(), *at, at + large.width()].map(shade);
                return own - above.max(below) > 8 || above.min(below) - own > 8;
            }).count();
        };
        let mut all = 0;
        for turn in 0..8_usize
        {
            let pixels = (0..24_usize).flat_map(|row| {
                return (0..24_usize).map(move |column| {
                    // The house gets darker towards its wall, here sooner and there later.
                    let faint = (row / 4 * 5 + turn).rem_euclid(8);
                    let shade = match column
                    {
                        0..=11 => 150 - column.saturating_sub(4) * faint,
                        12 => 70 + faint * 4,
                        _ => 24_usize.saturating_sub(column) * faint / 8,
                    };
                    return Color32::from_gray(u8::try_from(shade).unwrap_or(u8::MAX));
                });
            });
            let large = enlarged(&ColorImage { size: [24, 24], pixels: pixels.collect() }, 3);
            all += teeth(&large);
        }
        // Ten times as many come when the walk to the end of an edge stops at once.
        assert!(all <= 8, "{all} teeth");
    }

    #[test]
    fn a_shade_that_goes_over_slowly_stays_one()
    {
        let pixels = (0..24).flat_map(|_| return (0..24_u8).map(|column| return Color32::from_gray(20 + column * 8)));
        let large = enlarged(&ColorImage { size: [24, 24], pixels: pixels.collect() }, 2);
        let row: Vec<u8> = large.pixels.iter().skip(96 * 48 + 16).take(64).map(|pixel| return pixel.r()).collect();
        assert!(row.windows(2).all(|pair| return pair.iter().max().zip(pair.iter().min()).is_some_and(|(most, least)| return most - least <= 4)), "{row:?}");
    }
}
