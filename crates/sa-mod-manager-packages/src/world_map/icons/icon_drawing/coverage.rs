//! How much of each pixel a shape covers. A line of pixels is cut into a few thin rows,
//! on which the shape is a handful of stretches whose ends are exact.

use super::SQUARE;

/// An outline: the last point leads back to the first.
pub(super) type Contour = Vec<[f32; 2]>;

/// What several groups of outlines cover together. Within a group an outline in
/// another one is a hole.
pub(super) type Shape = Vec<Vec<Contour>>;

/// The side of the picture in pixels.
pub(super) const SIDE: usize = 224;

/// Into how many thin rows a line of pixels is cut.
const ROWS: u8 = 5;

/// How many corners stand for a circle.
const ROUND: u8 = 28;

pub(super) fn disc([left, top]: [f32; 2], radius: f32) -> Contour
{
    return (0..ROUND)
        .map(|corner| {
            let angle = std::f32::consts::TAU * f32::from(corner) / f32::from(ROUND);
            return [left + radius * angle.cos(), top + radius * angle.sin()];
        })
        .collect();
}

/// One side of an outline, from its upper to its lower end.
struct Side
{
    from: [f32; 2],
    to: [f32; 2],
}

/// The sides of a group that can meet a row, and how far up and down they reach.
struct Group
{
    sides: Vec<Side>,
    top: f32,
    bottom: f32,
}

impl Group
{
    fn of(contours: &[Contour], scale: f32) -> Self
    {
        let mut group = Self { sides: Vec::new(), top: f32::MAX, bottom: f32::MIN };
        for contour in contours
        {
            for (from, to) in contour.iter().zip(contour.iter().skip(1).chain(contour.first()))
            {
                let [from, to] = [from, to].map(|point| return point.map(|part| return part * scale));
                let (from, to) = if from[1] <= to[1] { (from, to) } else { (to, from) };
                (group.top, group.bottom) = (group.top.min(from[1]), group.bottom.max(to[1]));
                group.sides.push(Side { from, to });
            }
        }
        return group;
    }

    /// The stretches of a row that lie within the group.
    fn stretches(&self, row: f32) -> Vec<[f32; 2]>
    {
        if row < self.top || row >= self.bottom
        {
            return Vec::new();
        }
        let met = self.sides.iter().filter(|side| return side.from[1] <= row && row < side.to[1]);
        let mut meets: Vec<f32> = met.map(|side| return side.from[0] + (side.to[0] - side.from[0]) * (row - side.from[1]) / (side.to[1] - side.from[1])).collect();
        meets.sort_by(f32::total_cmp);
        return meets.as_chunks().0.to_vec();
    }
}

/// The share of every pixel that the shape covers, line by line.
pub(super) fn coverage(shape: &Shape) -> Vec<f32>
{
    // cast: allow a side of a few hundred pixels
    let side = SIDE as f32;
    let groups: Vec<Group> = shape.iter().map(|contours| return Group::of(contours, side / SQUARE)).collect();
    let mut all = Vec::with_capacity(SIDE.saturating_mul(SIDE));
    for line in 0..SIDE
    {
        // cast: allow a side of a few hundred pixels
        let top = line as f32;
        let met: Vec<&Group> = groups.iter().filter(|group| return group.top < top + 1.0 && group.bottom > top).collect();
        let mut pixels = vec![0.0_f32; SIDE];
        for row in 0..ROWS
        {
            let at = top + (f32::from(row) + 0.5) / f32::from(ROWS);
            let mut stretches: Vec<[f32; 2]> = met.iter().flat_map(|group| return group.stretches(at)).collect();
            stretches.sort_by(|one, other| return one[0].total_cmp(&other[0]));
            let mut done = 0.0_f32;
            for [from, to] in stretches
            {
                // What an earlier stretch covers is not counted twice.
                let (from, to) = (from.max(done), to.min(side));
                if to > from
                {
                    cover(&mut pixels, from, to);
                    done = to;
                }
            }
        }
        all.extend(pixels.into_iter().map(|sum| return (sum / f32::from(ROWS)).min(1.0)));
    }
    return all;
}

fn cover(pixels: &mut [f32], from: f32, to: f32)
{
    // cast: allow both lie within the picture
    let (first, last) = (from as usize, to.ceil() as usize);
    for (column, pixel) in pixels.iter_mut().enumerate().take(last).skip(first)
    {
        // cast: allow a side of a few hundred pixels
        let left = column as f32;
        *pixel += to.min(left + 1.0) - from.max(left);
    }
}

/// The same with everything covered that it encloses, as the inside of a letter is.
pub(super) fn holes_filled(covered: &[f32]) -> Vec<f32>
{
    let is_open = |at: usize| return covered.get(at).is_some_and(|cover| return *cover < 0.5);
    let mut is_outside = vec![false; covered.len()];
    let last = SIDE.saturating_sub(1);
    // From the border inwards, over all that is not covered.
    let mut next: Vec<usize> = (0..SIDE).flat_map(|at| return [at, last.saturating_mul(SIDE).saturating_add(at), at.saturating_mul(SIDE), at.saturating_mul(SIDE).saturating_add(last)]).collect();
    while let Some(at) = next.pop()
    {
        if is_open(at) && let Some(outside) = is_outside.get_mut(at).filter(|outside| return !**outside)
        {
            *outside = true;
            let column = at.checked_rem(SIDE).unwrap_or(0);
            next.extend(at.checked_sub(SIDE));
            next.extend(Some(at.saturating_add(SIDE)).filter(|below| return *below < covered.len()));
            next.extend((column > 0).then(|| return at.saturating_sub(1)));
            next.extend((column < last).then(|| return at.saturating_add(1)));
        }
    }
    let is_near_outside = |at: usize| {
        let beside = [Some(at), at.checked_sub(1), at.checked_add(1), at.checked_sub(SIDE), at.checked_add(SIDE)];
        return beside.into_iter().flatten().any(|at| return is_outside.get(at).copied().unwrap_or(true));
    };
    return covered.iter().enumerate().map(|(at, cover)| return if is_near_outside(at) { *cover } else { 1.0 }).collect();
}
