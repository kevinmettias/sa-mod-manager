//! One triangle in the places a painting looks at.

use std::ops::Range;

use super::{COLUMNS, Canvas, ROW_SHIFTS, ROWS};

/// The byte that says that a place is covered.
const COVERED: u32 = 0xff00_0000;

/// A triangle, measured in rows and columns of places.
pub(crate) struct Shape
{
    /// Its sides, each from its upper to its lower end. A side that two triangles
    /// have in common is the same one for both, to the last digit.
    sides: [[[f32; 2]; 2]; 3],
    color: Coloring,
    /// How high it lies, where that says what is seen.
    height: Option<Slope>,
}

/// What a triangle leaves in the places it covers.
pub(crate) enum Coloring
{
    Even(u32),
    /// The three channels of the colour.
    Graded([Slope; 3]),
}

/// A value that changes evenly over a triangle.
#[derive(Clone, Copy)]
pub(crate) struct Slope
{
    /// Its value at the first corner, and where that is.
    value: f32,
    from: [f32; 2],
    /// How much it changes with a step to the right and with one down.
    across: f32,
    down: f32,
}

impl Shape
{
    /// The triangle with these corners, in the pixels of the area it is painted in.
    pub(super) fn of(corners: [[f32; 2]; 3], heights: Option<[f32; 3]>, color: Coloring) -> Self
    {
        let places = in_places(corners);
        let [first, second, third] = places;
        let sides = [side(first, second), side(second, third), side(third, first)];
        return Self { sides, color, height: heights.map(|heights| return Slope::over(places, heights)) };
    }

    /// Its first row of places, and the one after its last.
    pub(crate) fn rows(&self) -> [usize; 2]
    {
        let top = self.sides.iter().map(|side| return side[0][1]).fold(f32::INFINITY, f32::min);
        let bottom = self.sides.iter().map(|side| return side[1][1]).fold(f32::NEG_INFINITY, f32::max);
        return [index_from(top, 0.5), index_from(bottom, 0.5)];
    }

    /// Put the triangle into those of its rows that are in `rows`; `canvas` holds
    /// exactly these.
    pub(crate) fn fill(&self, canvas: &mut Canvas, rows: Range<usize>)
    {
        let across = canvas.across;
        let [first, last] = self.rows();
        for row in first.max(rows.start)..last.min(rows.end)
        {
            // cast: allow a painting has a few thousand rows at most
            let height = row as f32 + 0.5;
            let Some([left, right]) = self.width_at(height) else
            {
                continue;
            };
            let shift = ROW_SHIFTS.get(row % ROWS).copied().unwrap_or_default();
            let (start, end) = (index_from(left, shift), index_from(right, shift).min(across));
            let begins = row.saturating_sub(rows.start).saturating_mul(across);
            let reached = begins.saturating_add(start)..begins.saturating_add(end);
            let Some(places) = canvas.samples.get_mut(reached.clone()) else
            {
                continue;
            };
            // cast: allow as above
            let place_at = |step: usize| return [start.saturating_add(step) as f32 + shift, height];
            match (&self.height, &self.color)
            {
                (None, Coloring::Even(color)) => places.fill(*color),
                (None, color) =>
                {
                    for (step, place) in places.iter_mut().enumerate()
                    {
                        *place = color.at(place_at(step));
                    }
                }
                (Some(slope), color) =>
                {
                    let highest = canvas.heights.get_mut(reached).unwrap_or_default();
                    for (step, (place, highest)) in places.iter_mut().zip(highest).enumerate()
                    {
                        let at = place_at(step);
                        let own = slope.at(at);
                        if own >= *highest
                        {
                            *highest = own;
                            *place = color.at(at);
                        }
                    }
                }
            }
        }
    }

    /// Where the triangle begins and ends at a height; none where it is not.
    fn width_at(&self, height: f32) -> Option<[f32; 2]>
    {
        let mut width: Option<[f32; 2]> = None;
        for [upper, lower] in &self.sides
        {
            if upper[1] <= height && height < lower[1]
            {
                let at = upper[0] + (height - upper[1]) * (lower[0] - upper[0]) / (lower[1] - upper[1]);
                let [left, right] = width.unwrap_or([at, at]);
                width = Some([left.min(at), right.max(at)]);
            }
        }
        return width;
    }
}

impl Coloring
{
    /// The colours of the corners, which go over into each other where they differ.
    pub(super) fn of(corners: [[f32; 2]; 3], colors: [[u8; 3]; 3]) -> Self
    {
        let [first, second, third] = colors.map(|color| return color.map(f32::from));
        if colors.iter().all(|other| return Some(other) == colors.first())
        {
            return Self::Even(packed(first));
        }
        let places = in_places(corners);
        let channel = |channel: usize| {
            let of = |color: [f32; 3]| return color.get(channel).copied().unwrap_or_default();
            return Slope::over(places, [of(first), of(second), of(third)]);
        };
        return Self::Graded([channel(0), channel(1), channel(2)]);
    }

    fn at(&self, place: [f32; 2]) -> u32
    {
        return match self
        {
            Self::Even(color) => *color,
            Self::Graded(channels) => packed(channels.map(|channel| return channel.at(place))),
        };
    }
}

impl Slope
{
    /// A value that is known at three corners. Where they are on one line, it is the
    /// one of the first corner everywhere.
    fn over([first, second, third]: [[f32; 2]; 3], [value, to_second, to_third]: [f32; 3]) -> Self
    {
        let ([ax, ay], [bx, by]) = (between(first, second), between(first, third));
        let twice_the_area = ax * by - ay * bx;
        let (a, b) = (to_second - value, to_third - value);
        let [across, down] = if twice_the_area.abs() < f32::EPSILON
        {
            [0.0; 2]
        }
        else
        {
            [(a * by - b * ay) / twice_the_area, (b * ax - a * bx) / twice_the_area]
        };
        return Self { value, from: first, across, down };
    }

    fn at(&self, [x, y]: [f32; 2]) -> f32
    {
        return self.value + (x - self.from[0]) * self.across + (y - self.from[1]) * self.down;
    }
}

/// Corners in pixels as rows and columns of places.
fn in_places(corners: [[f32; 2]; 3]) -> [[f32; 2]; 3]
{
    // cast: allow both are small whole numbers
    return corners.map(|[x, y]| return [x * COLUMNS as f32, y * ROWS as f32]);
}

fn between(from: [f32; 2], to: [f32; 2]) -> [f32; 2]
{
    return [to[0] - from[0], to[1] - from[1]];
}

/// A side from its upper to its lower end, and from left to right when it is level.
fn side(one: [f32; 2], other: [f32; 2]) -> [[f32; 2]; 2]
{
    let is_first = one[1].total_cmp(&other[1]).then(one[0].total_cmp(&other[0])).is_le();
    return if is_first { [one, other] } else { [other, one] };
}

/// The first place at or after a distance, where each lies `shift` into its step.
fn index_from(distance: f32, shift: f32) -> usize
{
    // cast: allow what is left of the picture counts as its edge, and the rest is small
    return (distance - shift).ceil().max(0.0) as usize;
}

/// A covered place of this colour.
fn packed(color: [f32; 3]) -> u32
{
    // cast: allow a colour is between 0 and 255
    let [red, green, blue] = color.map(|channel| return channel.round().clamp(0.0, 255.0) as u8);
    return u32::from_le_bytes([red, green, blue, 0]) | COVERED;
}
