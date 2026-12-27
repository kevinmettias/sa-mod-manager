//! Outlines without the small waves that a game's texture compression leaves on
//! them. It keeps only a few shades between two colours, so the line on which they
//! meet jumps by a part of a pixel here and there. Each pixel of an edge becomes
//! the mean of those that follow on the same edge, before and behind it. Nothing is
//! mixed across the edge, and where it turns sharply, little is mixed at all.

use super::{CHANNELS, Patch, PixelArea, count, steps};

/// How far an edge is followed each way, in pixels of the patch, and how soon what
/// is found there counts less.
const REACH: i32 = 6;
const NEARNESS: f32 = 3.2;

/// The direction of an edge is the mean over this many pixels around it.
const AROUND: i32 = 3;
const AROUND_NEARNESS: f32 = 1.6;

/// An edge is followed no further than to where it runs less clearly than this: to
/// a corner, or to where another edge meets it. So corners stay corners.
const LEAST_CLEAR: f32 = 0.35;

/// A pixel whose surroundings change less than this is even ground.
const LEAST_CHANGE: f32 = 6.0;

/// The colours that tell an edge; the last channel is how solid a pixel is.
const SEEN_CHANNELS: usize = 3;

/// How much wider than the smoothed part the patch has to be on every side.
pub(super) const MARGIN: i32 = REACH + AROUND + 2;

/// How clearly the edges run at each pixel of a part: 1 on a straight one and on
/// even ground, less where edges cross or turn.
pub(super) struct Clearness
{
    area: PixelArea,
    values: Vec<f32>,
}

impl Clearness
{
    /// At a place between the pixels.
    pub(super) fn at(&self, [across, down]: [f32; 2]) -> f32
    {
        let (left, top) = (across.floor(), down.floor());
        let (beside, below) = (across - left, down - top);
        let within = |at: i32, from: i32, side: i32| return at.saturating_sub(from).clamp(0, side.saturating_sub(1).max(0));
        let value = |column: f32, row: f32| {
            // cast: allow a place lies on a picture, whose sides an i32 holds
            let (x, y) = (within(column as i32, self.area.left, self.area.width), within(row as i32, self.area.top, self.area.height));
            let place = usize::try_from(y.saturating_mul(self.area.width).saturating_add(x)).unwrap_or(0);
            return self.values.get(place).copied().unwrap_or(1.0);
        };
        let upper = value(left, top) * (1.0 - beside) + value(left + 1.0, top) * beside;
        let lower = value(left, top + 1.0) * (1.0 - beside) + value(left + 1.0, top + 1.0) * beside;
        return upper * (1.0 - below) + lower * below;
    }
}

/// How the colours change around a pixel: across, down, and both together.
#[derive(Clone, Copy, Default)]
struct Change
{
    across: f32,
    down: f32,
    both: f32,
}

/// The way an edge runs at a pixel, and how clearly: from 0, where edges cross or
/// turn, to 1 on a straight one.
#[derive(Clone, Copy)]
struct Course
{
    along: [f32; 2],
    clearness: f32,
}

impl Patch
{
    /// A part of this patch with smooth outlines, and how clearly they run.
    pub(super) fn smoothed(&self, area: PixelArea) -> (Self, Clearness)
    {
        let courses = self.courses();
        let mut colors = Vec::with_capacity(count(area));
        let mut values = Vec::with_capacity(count(area));
        for row in steps(area.top, area.height)
        {
            for column in steps(area.left, area.width)
            {
                colors.push(self.mean_along(&courses, column, row));
                let course = courses.get(self.place(column, row)).copied().flatten();
                values.push(course.map_or(1.0, |course| return course.clearness));
            }
        }
        return (Self { area, whole: self.whole, colors }, Clearness { area, values });
    }

    fn mean_along(&self, courses: &[Option<Course>], column: i32, row: i32) -> [f32; CHANNELS]
    {
        let own = self.color(column, row);
        let Some(course) = courses.get(self.place(column, row)).copied().flatten() else
        {
            return own;
        };
        let (mut sum, mut weights) = (own, 1.0_f32);
        for sign in [1.0_f32, -1.0]
        {
            // cast: allow a place lies on a picture, whose sides an f32 holds exactly
            let mut at = [column as f32, row as f32];
            let mut along = course.along.map(|part| return part * sign);
            let mut clearness = course.clearness;
            for step in 1..=REACH
            {
                at = [at[0] + along[0], at[1] + along[1]];
                // cast: allow a place lies on a picture, and a step is a handful
                let near = self.place(at[0].round() as i32, at[1].round() as i32);
                let away = step as f32 / NEARNESS;
                let Some(next) = courses.get(near).copied().flatten() else
                {
                    break;
                };
                clearness = clearness.min(next.clearness);
                if clearness < LEAST_CLEAR
                {
                    break;
                }
                let weight = (-0.5 * away * away).exp() * (clearness - LEAST_CLEAR) / (1.0 - LEAST_CLEAR);
                for (channel, total) in sum.iter_mut().enumerate()
                {
                    *total += self.value_at(at, channel) * weight;
                }
                weights += weight;
                let is_onward = next.along[0] * along[0] + next.along[1] * along[1] >= 0.0;
                along = if is_onward { next.along } else { next.along.map(|part| return -part) };
            }
        }
        return sum.map(|total| return total / weights);
    }

    /// The course of the edge at every pixel; none on even ground.
    fn courses(&self) -> Vec<Option<Course>>
    {
        let PixelArea { left, top, width, height } = self.area;
        let mut changes = Vec::with_capacity(self.colors.len());
        for row in steps(top, height)
        {
            for column in steps(left, width)
            {
                changes.push(self.change_at(column, row));
            }
        }
        let shares: Vec<(i32, f32)> = (-AROUND..=AROUND)
            .map(|step| {
                // cast: allow a step is a handful
                let away = step as f32 / AROUND_NEARNESS;
                return (step, (-0.5 * away * away).exp());
            })
            .collect();
        let changes = self.mean_of_changes(&changes, &shares, [1, 0]);
        let changes = self.mean_of_changes(&changes, &shares, [0, 1]);
        return changes.into_iter().map(course_of).collect();
    }

    fn change_at(&self, column: i32, row: i32) -> Change
    {
        let color = |across: i32, down: i32| return self.color(column.saturating_add(across), row.saturating_add(down));
        let [above_left, above, above_right] = [-1, 0, 1].map(|across| return color(across, -1));
        let [before, behind] = [-1, 1].map(|across| return color(across, 0));
        let [below_left, below, below_right] = [-1, 0, 1].map(|across| return color(across, 1));
        let mut change = Change::default();
        for channel in 0..SEEN_CHANNELS
        {
            let of = |color: &[f32; CHANNELS]| return color.get(channel).copied().unwrap_or(0.0);
            // The corners count as much as makes a slanted edge as strong as a straight one.
            let across = (of(&behind) - of(&before)) * 10.0 + (of(&above_right) - of(&above_left) + of(&below_right) - of(&below_left)) * 3.0;
            let down = (of(&below) - of(&above)) * 10.0 + (of(&below_left) - of(&above_left) + of(&below_right) - of(&above_right)) * 3.0;
            let (across, down) = (across / 32.0, down / 32.0);
            change.across += across * across;
            change.down += down * down;
            change.both += across * down;
        }
        return change;
    }

    /// The mean of the changes along one side of the patch.
    fn mean_of_changes(&self, changes: &[Change], shares: &[(i32, f32)], [across, down]: [i32; 2]) -> Vec<Change>
    {
        let PixelArea { left, top, width, height } = self.area;
        let whole: f32 = shares.iter().map(|(_, share)| return share).sum();
        let mut means = Vec::with_capacity(changes.len());
        for row in steps(top, height)
        {
            for column in steps(left, width)
            {
                let mut mean = Change::default();
                for (step, share) in shares
                {
                    let place = self.place(column.saturating_add(step.saturating_mul(across)), row.saturating_add(step.saturating_mul(down)));
                    let change = changes.get(place).copied().unwrap_or_default();
                    mean.across += change.across * share / whole;
                    mean.down += change.down * share / whole;
                    mean.both += change.both * share / whole;
                }
                means.push(mean);
            }
        }
        return means;
    }
}

/// Along an edge the colours change least.
fn course_of(change: Change) -> Option<Course>
{
    let sum = change.across + change.down;
    if sum < LEAST_CHANGE
    {
        return None;
    }
    let apart = (change.across - change.down).hypot(2.0 * change.both);
    let most = f32::midpoint(sum, apart);
    // Two ways to write the same direction; the longer one is the exact one.
    let (one, other) = ([-change.both, change.across - (sum - most)], [change.down - (sum - most), -change.both]);
    let length = |way: [f32; 2]| return way[0].hypot(way[1]);
    // `one` and `other` stand across each other's zero, so one of them has a length.
    let along = if length(one) >= length(other) { one } else { other };
    let long = length(along);
    if long < f32::EPSILON
    {
        return None;
    }
    return Some(Course { along: along.map(|part| return part / long), clearness: apart / sum });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::{Color32, ColorImage};

    const TIMES: u32 = 3;
    const SCALE: usize = 8;

    /// A picture whose pixels are as light as `share` says, in the few shades that
    /// texture compression leaves.
    fn picture(side: usize, share: impl Fn(f32, f32) -> f32) -> ColorImage
    {
        let places = (0..side).flat_map(|row| return (0..side).map(move |column| return (column, row)));
        let pixels = places.map(|(column, row)| {
            // cast: allow a place in a small picture, and one of four shades
            let few = (share(column as f32 + 0.5, row as f32 + 0.5).clamp(0.0, 1.0) * 3.0).round() / 3.0;
            return Color32::from_gray((20.0 + 200.0 * few).round() as u8);
        });
        return ColorImage { size: [side, side], pixels: pixels.collect() };
    }

    fn redrawn(picture: &ColorImage) -> ColorImage
    {
        let side = i32::try_from(picture.width().saturating_mul(SCALE)).expect("a size");
        return Patch::enlarged(picture, PixelArea { left: 0, top: 0, width: side, height: side }, TIMES, true).image();
    }

    #[test]
    fn a_jagged_outline_becomes_a_straight_one()
    {
        // Light to the right of a line that leans by a third.
        let line = |row: f32| return 8.0 + row / 3.0;
        let large = redrawn(&picture(32, |column, row| return column - line(row) + 0.5));
        for row in (8 * SCALE)..(24 * SCALE)
        {
            let dark = large.pixels.iter().skip(row * large.width()).take(large.width()).filter(|pixel| return pixel.r() < 120).count();
            // cast: allow a place in a small picture
            let meant = line((row as f32 + 0.5) / 8.0) * 8.0;
            assert!((dark as f32 - meant).abs() <= 1.6, "row {row}: {dark} instead of {meant}");
        }
    }

    #[test]
    fn a_corner_stays_a_corner()
    {
        let large = redrawn(&picture(24, |column, row| return if (8.0..16.0).contains(&column) && (8.0..16.0).contains(&row) { 1.0 } else { 0.0 }));
        let shade = |at: usize| return large.pixels.get(at * large.width() + at).expect("a pixel").r();
        let from = 8 * SCALE;
        assert!(shade(from - 3) < 60, "nothing grows over the corner");
        assert!(shade(from + 5) > 180, "less than a pixel of the picture is taken from it");
    }
}
