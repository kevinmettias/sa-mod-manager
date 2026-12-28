//! One triangle in the places a painting looks at.

use std::ops::Range;

use super::{COLUMNS, ROW_SHIFTS, ROWS};

/// The byte that says that a place is covered.
const COVERED: u32 = 0xff00_0000;

/// A triangle, measured in rows and columns of places.
pub(super) struct Shape
{
    /// Its sides, each from its upper to its lower end. A side that two triangles
    /// have in common is the same one for both, to the last digit.
    sides: [[[f32; 2]; 2]; 3],
    color: Coloring,
}

enum Coloring
{
    Even(u32),
    /// The colour at the first corner, and how much each channel changes with a
    /// step to the right and with one down.
    Graded { from: [f32; 2], color: [f32; 3], across: [f32; 3], down: [f32; 3] },
}

impl Shape
{
    pub(super) fn of(places: [[f32; 2]; 3], colors: [[u8; 3]; 3]) -> Self
    {
        // cast: allow both are small whole numbers
        let [first, second, third] = places.map(|[x, y]| return [x * COLUMNS as f32, y * ROWS as f32]);
        let sides = [side(first, second), side(second, third), side(third, first)];
        return Self { sides, color: Coloring::of([first, second, third], colors) };
    }

    /// Its first row of places, and the one after its last.
    pub(super) fn rows(&self) -> [usize; 2]
    {
        let top = self.sides.iter().map(|side| return side[0][1]).fold(f32::INFINITY, f32::min);
        let bottom = self.sides.iter().map(|side| return side[1][1]).fold(f32::NEG_INFINITY, f32::max);
        return [index_from(top, 0.5), index_from(bottom, 0.5)];
    }

    /// Put the triangle into those of its rows that are in `rows`; `samples` holds
    /// exactly these.
    pub(super) fn fill(&self, samples: &mut [u32], across: usize, rows: Range<usize>)
    {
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
            let Some(places) = samples.get_mut(begins.saturating_add(start)..begins.saturating_add(end)) else
            {
                continue;
            };
            match &self.color
            {
                Coloring::Even(color) => places.fill(*color),
                graded @ Coloring::Graded { .. } =>
                {
                    for (step, place) in places.iter_mut().enumerate()
                    {
                        // cast: allow as above
                        *place = graded.at([start.saturating_add(step) as f32 + shift, height]);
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
    fn of([first, second, third]: [[f32; 2]; 3], colors: [[u8; 3]; 3]) -> Self
    {
        let [color, to_second, to_third] = colors.map(|color| return color.map(f32::from));
        let ([ax, ay], [bx, by]) = (between(first, second), between(first, third));
        let twice_the_area = ax * by - ay * bx;
        if colors.iter().all(|other| return Some(other) == colors.first()) || twice_the_area.abs() < f32::EPSILON
        {
            return Self::Even(packed(color));
        }
        let change = |channel: usize| {
            let from = |of: [f32; 3]| return of.get(channel).copied().unwrap_or_default();
            let (a, b) = (from(to_second) - from(color), from(to_third) - from(color));
            return [(a * by - b * ay) / twice_the_area, (b * ax - a * bx) / twice_the_area];
        };
        let changes = [change(0), change(1), change(2)];
        return Self::Graded { from: first, color, across: changes.map(|change| return change[0]), down: changes.map(|change| return change[1]) };
    }

    fn at(&self, [x, y]: [f32; 2]) -> u32
    {
        return match self
        {
            Self::Even(color) => *color,
            Self::Graded { from, color, across, down } =>
            {
                let [right, below] = [x - from[0], y - from[1]];
                let [red, green, blue] = [0usize, 1, 2].map(|channel| {
                    let part = |of: &[f32; 3]| return of.get(channel).copied().unwrap_or_default();
                    return part(color) + right * part(across) + below * part(down);
                });
                packed([red, green, blue])
            }
        };
    }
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
