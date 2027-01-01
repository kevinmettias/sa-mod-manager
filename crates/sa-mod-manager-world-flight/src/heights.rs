//! How high the world is at each place: the top of whatever stands there. The map knows no
//! heights, and what is marked on it has to stand on the ground.

use std::sync::atomic::{AtomicU32, Ordering};

/// A cell is so many metres wide.
const CELL: f32 = 4.0;
/// The world is made larger by this much on every side.
const RIM: f32 = 64.0;
/// Heights are kept as whole numbers of this many to a metre, above the lowest one.
const FINENESS: f32 = 64.0;
const LOWEST: f32 = -2000.0;
/// Nothing stands there.
const NOTHING: u32 = 0;
/// A height takes so many bits. Above them stands how well it is known.
const HEIGHT_BITS: u32 = 24;
/// A side has at most so many cells.
const MOST_CELLS: f32 = 4096.0;

/// Many threads may write into it at the same time.
pub struct Heights
{
    corner: [f32; 2],
    cell: f32,
    width: usize,
    height: usize,
    cells: Vec<AtomicU32>,
}

impl Heights
{
    /// Room for a world that reaches from one corner to the other.
    #[must_use]
    pub fn over(least: [f32; 2], most: [f32; 2]) -> Self
    {
        let sides = [most[0] - least[0], most[1] - least[1]].map(|side| return side.max(0.0) + 2.0 * RIM);
        let cell = CELL.max(sides[0].max(sides[1]) / MOST_CELLS);
        // cast: allow a side has at most a few thousand cells
        let [width, height] = sides.map(|side| return (side / cell).ceil() as usize);
        let cells = std::iter::repeat_with(|| return AtomicU32::new(NOTHING)).take(width.saturating_mul(height)).collect();
        return Self { corner: [least[0] - RIM, least[1] - RIM], cell, width, height, cells };
    }

    fn cell_of(&self, [x, y]: [f32; 2]) -> [f32; 2]
    {
        return [(x - self.corner[0]) / self.cell, (y - self.corner[1]) / self.cell];
    }

    fn at_cell(&self, column: usize, row: usize) -> Option<&AtomicU32>
    {
        return (column < self.width).then(|| return self.cells.get(row.checked_mul(self.width)?.checked_add(column)?)).flatten();
    }

    /// Put a triangle into it: every cell it covers is at least as high from now on.
    pub fn cover(&self, corners: [[f32; 3]; 3])
    {
        self.cover_as(0, corners);
    }

    /// The same by something that is more or less like what is there. What is known better
    /// counts alone, even when it is lower: the simple version of a hill lies above its roads.
    pub(crate) fn cover_as(&self, rank: u8, corners: [[f32; 3]; 3])
    {
        let [one, two, three] = corners.map(|[x, y, z]| {
            let [column, row] = self.cell_of([x, y]);
            return [column, row, z];
        });
        for corner in [one, two, three]
        {
            self.raise([corner[0].floor(), corner[1].floor()], corner[2], rank);
        }
        let turn = |[a, b, _]: [f32; 3], [p, q, _]: [f32; 3], [x, y]: [f32; 2]| return (p - a) * (y - b) - (q - b) * (x - a);
        let whole = turn(one, two, [three[0], three[1]]);
        if whole.abs() < 1e-6
        {
            return;
        }
        let span = |pick: fn([f32; 3]) -> f32, most: usize| {
            let numbers = [pick(one), pick(two), pick(three)];
            let least = numbers.iter().copied().fold(f32::MAX, f32::min).floor().max(0.0);
            let last = numbers.iter().copied().fold(f32::MIN, f32::max).ceil();
            // cast: allow both lie within the few thousand cells of a side
            return (least as usize, (last.max(0.0) as usize).min(most));
        };
        let ((left, right), (low, high)) = (span(|corner| return corner[0], self.width), span(|corner| return corner[1], self.height));
        for row in low..high
        {
            for column in left..right
            {
                // cast: allow a side has at most a few thousand cells
                let middle = [column as f32 + 0.5, row as f32 + 0.5];
                let shares = [turn(two, three, middle) / whole, turn(three, one, middle) / whole, turn(one, two, middle) / whole];
                if shares.iter().all(|share| return *share >= 0.0)
                {
                    let height = shares[0] * one[2] + shares[1] * two[2] + shares[2] * three[2];
                    self.raise([middle[0].floor(), middle[1].floor()], height, rank);
                }
            }
        }
    }

    fn raise(&self, [column, row]: [f32; 2], height: f32, rank: u8)
    {
        if column < 0.0 || row < 0.0
        {
            return;
        }
        // cast: allow a place beyond the last cell has none, and a height is some thousand metres
        let (column, row, kept) = (column as usize, row as usize, ((height - LOWEST).max(0.0) * FINENESS) as u32);
        if let Some(cell) = self.at_cell(column, row)
        {
            let most = (1 << HEIGHT_BITS) - 1;
            cell.fetch_max(kept.saturating_add(1).min(most) | u32::from(rank) << HEIGHT_BITS, Ordering::Relaxed);
        }
    }

    /// The height at a place; `None` where nothing stands, or nothing is known yet.
    #[must_use]
    pub fn at(&self, place: [f32; 2]) -> Option<f32>
    {
        let [column, row] = self.cell_of(place);
        if column < 0.0 || row < 0.0
        {
            return None;
        }
        // cast: allow a place beyond the last cell has none
        let kept = self.at_cell(column as usize, row as usize)?.load(Ordering::Relaxed) & ((1 << HEIGHT_BITS) - 1);
        // cast: allow a height is kept as a number of some hundred thousand
        return (kept != NOTHING).then(|| return kept.saturating_sub(1) as f32 / FINENESS + LOWEST);
    }

    /// Where a look from `eye` along `way` first comes below the ground. `most` is how far it
    /// is followed, in steps of `way`.
    #[must_use]
    pub fn met(&self, eye: [f32; 3], way: [f32; 3], most: f32) -> Option<[f32; 3]>
    {
        const STEPS: u16 = 600;
        let at = |step: f32| return [eye[0] + way[0] * step, eye[1] + way[1] * step, eye[2] + way[2] * step];
        let is_below = |[x, y, z]: [f32; 3]| return self.at([x, y]).is_some_and(|ground| return z <= ground);
        let mut before = 0.0;
        for number in 1..=STEPS
        {
            // Closer to the eye the steps are smaller.
            let share = f32::from(number) / f32::from(STEPS);
            let step = most * share * share;
            if is_below(at(step))
            {
                let (mut above, mut below) = (before, step);
                for _ in 0..12
                {
                    let middle = f32::midpoint(above, below);
                    if is_below(at(middle)) { below = middle } else { above = middle }
                }
                return Some(at(below));
            }
            before = step;
        }
        return None;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Flat ground of 400 by 400 metres at the height 10 with a tower of 80 on it.
    fn ground() -> Heights
    {
        let heights = Heights::over([0.0, 0.0], [400.0, 400.0]);
        let square = |left: f32, right: f32, height: f32| {
            let corner = |x: f32, y: f32| return [x, y, height];
            heights.cover([corner(left, left), corner(right, left), corner(right, right)]);
            heights.cover([corner(left, left), corner(left, right), corner(right, right)]);
        };
        square(0.0, 400.0, 10.0);
        square(200.0, 220.0, 80.0);
        return heights;
    }

    #[test]
    fn the_highest_thing_at_a_place_counts()
    {
        let heights = ground();
        assert!(heights.at([50.0, 300.0]).is_some_and(|height| return (height - 10.0).abs() < 0.1));
        assert!(heights.at([210.0, 210.0]).is_some_and(|height| return (height - 80.0).abs() < 0.1));
        assert_eq!(heights.at([-40.0, 10.0]), None, "nothing stands there");
        assert_eq!(heights.at([-4000.0, 9000.0]), None);
    }

    #[test]
    fn a_slope_rises_evenly_and_a_small_triangle_still_counts()
    {
        let heights = Heights::over([0.0, 0.0], [100.0, 100.0]);
        heights.cover([[0.0, 0.0, 0.0], [100.0, 0.0, 100.0], [100.0, 100.0, 100.0]]);
        assert!(heights.at([50.0, 10.0]).is_some_and(|height| return (height - 50.0).abs() < 4.0));
        heights.cover([[30.1, 80.1, 7.0], [30.2, 80.1, 7.0], [30.1, 80.2, 7.0]]);
        assert!(heights.at([30.1, 80.1]).is_some_and(|height| return (height - 7.0).abs() < 0.1));
    }

    #[test]
    fn a_look_stops_at_the_first_thing_in_its_way()
    {
        let heights = ground();
        let down = heights.met([50.0, 50.0, 200.0], [0.0, 0.0, -1.0], 500.0).expect("the ground");
        assert!((down[2] - 10.0).abs() < 0.5);
        let slanted = heights.met([100.0, 210.0, 60.0], [1.0, 0.0, -0.2], 500.0).expect("the tower");
        assert!((slanted[0] - 200.0).abs() < 6.0, "{slanted:?}");
        assert!(heights.met([50.0, 50.0, 200.0], [0.0, 0.0, 1.0], 500.0).is_none(), "only sky");
    }
}
