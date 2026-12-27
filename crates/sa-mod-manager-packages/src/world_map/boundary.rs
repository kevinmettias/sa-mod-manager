//! The ground that goes by one name, and the line around it. The games draw a
//! district as one or more outlines that overlap each other and hold smaller
//! districts, so its boundary is worked out from who owns the ground on both
//! sides of each line.

use super::areas::{Bounds, sides};
use std::collections::BTreeMap;

type Place = [f64; 2];

/// Sides nearer to each other than this part of the area's size are one. The
/// games' boxes often miss each other by less than a step.
const SAME_SIDE: f64 = 1e-4;
/// How far beside a line the ground is looked at. It is less than two sides are
/// apart, so what is between them is not missed.
const BESIDE: f64 = 1e-5;
/// The same for the places where sides meet, which are worked out anew for each.
const SAME_PLACE: f64 = 1e-6;

/// A hole in the ground that is a smaller share of it than this is closed: the
/// games' boxes do not always meet.
const SLIT: f64 = 1.0 / 250.0;

/// Where the corners of some outlines go so that no two sides nearly meet.
pub(super) struct Settled
{
    /// Along each axis the places that are kept, in order.
    kept: [Vec<f64>; 2],
}

impl Settled
{
    pub(super) fn of<'p>(corners: impl Iterator<Item = &'p Place> + Clone) -> Self
    {
        let [wide, high] = Bounds::of(corners.clone()).sides();
        let near = wide.max(high) * SAME_SIDE;
        let settle = |mut along: Vec<f64>| {
            along.sort_by(f64::total_cmp);
            along.dedup_by(|next, kept| return *next - *kept <= near);
            return along;
        };
        return Self { kept: [settle(corners.clone().map(|[x, _]| return *x).collect()), settle(corners.map(|[_, y]| return *y).collect())] };
    }

    /// The kept place at or just before this one.
    pub(super) fn place(&self, [x, y]: Place) -> Place
    {
        let [across, up] = &self.kept;
        let settle = |kept: &[f64], along: f64| {
            let after = kept.partition_point(|place| return *place <= along);
            return after.checked_sub(1).and_then(|at| return kept.get(at)).copied().unwrap_or(along);
        };
        return [settle(across, x), settle(up, y)];
    }
}

/// The ground of a district or a region.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AreaGround
{
    /// The lines around it and around what is cut out of it. Each ends where it
    /// begins.
    pub lines: Vec<Vec<Place>>,
    /// The ground itself in pieces of four corners that do not overlap.
    pub pieces: Vec<[Place; 4]>,
}

impl AreaGround
{
    /// The lines around it, without those around what is cut out of it. Unlike
    /// in `lines`, the corner a line begins with is not there again at its end.
    pub(super) fn outer_lines(&self) -> Vec<Vec<Place>>
    {
        let outer = self.lines.iter().filter(|line| return double_surface_left_of(line) >= 0.0);
        return outer.map(|line| return line.iter().skip(1).copied().collect()).collect();
    }

    /// Find the ground that `owns` holds. Its boundary runs only along the sides
    /// of these `outlines`. A hole in it is closed where `closes` says so of a
    /// place in it.
    pub(super) fn find(outlines: &[&[Place]], owns: impl Fn(Place) -> bool, closes: impl Fn(Place) -> bool) -> Self
    {
        let sides: Vec<Side> = outlines.iter().flat_map(|corners| return sides(corners)).map(|(from, to)| return Side { from, to }).collect();
        let [wide, high] = Bounds::of(outlines.iter().copied().flatten()).sides();
        let size = wide.max(high);
        let mut corners = Corners { reach: size * SAME_PLACE, ..Corners::default() };
        let mut bounds: BTreeMap<(usize, usize), ()> = BTreeMap::new();
        for side in &sides
        {
            for part in side.cut_by(&sides, size * SAME_PLACE)
            {
                let (left, right) = part.beside(size * BESIDE);
                // With the ground on its left, so that the parts join to lines.
                let part = match (owns(left), owns(right))
                {
                    (true, false) => part,
                    (false, true) => Side { from: part.to, to: part.from },
                    _ => continue,
                };
                let (from, to) = (corners.number(part.from), corners.number(part.to));
                if from != to
                {
                    bounds.insert((from, to), ());
                }
            }
        }
        let lines = joined(bounds.into_keys().collect()).into_iter();
        let mut lines: Vec<Vec<Place>> =
            lines.map(|line| return line.into_iter().filter_map(|corner| return corners.at(corner)).collect()).collect();
        // The ground lies on the left of a line, so a hole counts below zero.
        let ground: f64 = lines.iter().map(|line| return double_surface_left_of(line)).sum();
        lines.retain(|line| {
            let surface = double_surface_left_of(line);
            let inside = line.first().zip(line.get(1)).map(|(from, to)| return Side { from: *from, to: *to }.beside(size * BESIDE).1);
            return surface >= 0.0 || (-surface > ground * SLIT && !inside.is_some_and(&closes));
        });
        let sides: Vec<Side> =
            lines.iter().flat_map(|line| return line.iter().zip(line.iter().skip(1))).map(|(from, to)| return Side { from: *from, to: *to }).collect();
        return Self {
            lines: lines.into_iter().map(without_straight_corners).collect(),
            pieces: pieces(&sides, size * SAME_PLACE),
        };
    }
}

#[derive(Clone, Copy, Debug)]
struct Side
{
    from: Place,
    to: Place,
}

impl Side
{
    fn along(&self, part: f64) -> Place
    {
        let ([from_x, from_y], [to_x, to_y]) = (self.from, self.to);
        return [from_x + part * (to_x - from_x), from_y + part * (to_y - from_y)];
    }

    /// How long it is to the right and up.
    fn reach(&self) -> [f64; 2]
    {
        let ([from_x, from_y], [to_x, to_y]) = (self.from, self.to);
        return [to_x - from_x, to_y - from_y];
    }

    fn length(&self) -> f64
    {
        let [right, up] = self.reach();
        return right.hypot(up);
    }

    /// Where along it a place beside it is, and how far beside it, to the left
    /// above zero.
    fn seen_from(&self, [x, y]: Place) -> (f64, f64)
    {
        let ([right, up], [from_x, from_y], length) = (self.reach(), self.from, self.length());
        let (over, above) = (x - from_x, y - from_y);
        return ((over * right + above * up) / (length * length), (right * above - up * over) / length);
    }

    /// The places a little to the left and to the right of its middle.
    fn beside(&self, far: f64) -> (Place, Place)
    {
        let ([right, up], [x, y], length) = (self.reach(), self.along(0.5), self.length());
        let (aside, above) = (-up / length * far, right / length * far);
        return ([x + aside, y + above], [x - aside, y - above]);
    }

    /// Its parts between the places where another side meets it.
    fn cut_by(&self, others: &[Self], near: f64) -> Vec<Self>
    {
        let length = self.length();
        if length <= near
        {
            return Vec::new();
        }
        let mut cuts = vec![0.0, 1.0];
        for other in others
        {
            let (from, to) = (self.seen_from(other.from), self.seen_from(other.to));
            if from.1.abs() <= near
            {
                cuts.push(from.0);
            }
            if to.1.abs() <= near
            {
                cuts.push(to.0);
            }
            if (from.1 > near && to.1 < -near) || (from.1 < -near && to.1 > near)
            {
                cuts.push(from.0 + (to.0 - from.0) * from.1 / (from.1 - to.1));
            }
        }
        cuts.retain(|cut| return (0.0..=1.0).contains(cut));
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|next, last| return (*next - *last) * length <= near);
        let ends = cuts.iter().copied().zip(cuts.iter().copied().skip(1));
        return ends.map(|(from, to)| return Self { from: self.along(from), to: self.along(to) }).collect();
    }

    /// How far right it is at this height, which it reaches.
    fn across_at(&self, height: f64) -> f64
    {
        let ([_, up], [from_x, from_y], [to_x, _]) = (self.reach(), self.from, self.to);
        return from_x + (height - from_y) / up * (to_x - from_x);
    }
}

/// The corners of a boundary by number. Two that are as good as one place have
/// the same.
#[derive(Default)]
struct Corners
{
    places: Vec<Place>,
    /// Their numbers by a grid of this reach.
    grid: BTreeMap<(i64, i64), usize>,
    reach: f64,
}

impl Corners
{
    fn number(&mut self, place: Place) -> usize
    {
        let [x, y] = place.map(|along| return (along / self.reach).round());
        #[allow(clippy::cast_possible_truncation)]
        let cell = |right: f64, up: f64| return ((x + right) as i64, (y + up) as i64);
        let around = [0.0, -1.0, 1.0];
        let known = around.iter().flat_map(|right| return around.iter().map(move |up| return (*right, *up)));
        if let Some(number) = known.filter_map(|(right, up)| return self.grid.get(&cell(right, up))).next()
        {
            return *number;
        }
        let number = self.places.len();
        self.places.push(place);
        self.grid.insert(cell(0.0, 0.0), number);
        return number;
    }

    fn at(&self, number: usize) -> Option<Place>
    {
        return self.places.get(number).copied();
    }
}

/// Twice the surface that a line which ends where it begins has on its left.
fn double_surface_left_of(line: &[Place]) -> f64
{
    return line.iter().zip(line.iter().skip(1)).map(|([x, y], [next_x, next_y])| return x * next_y - next_x * y).sum();
}

/// Join the parts of the boundary to lines that end where they begin.
fn joined(parts: Vec<(usize, usize)>) -> Vec<Vec<usize>>
{
    let mut onward: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (from, to) in parts
    {
        onward.entry(from).or_default().push(to);
    }
    let mut lines = Vec::new();
    while let Some(start) = onward.keys().next().copied()
    {
        let mut line = vec![start];
        let mut at = start;
        while let Some(next) = onward.get_mut(&at).and_then(Vec::pop)
        {
            if onward.get(&at).is_some_and(Vec::is_empty)
            {
                onward.remove(&at);
            }
            line.push(next);
            at = next;
            if at == start
            {
                break;
            }
        }
        // One that ends elsewhere than it began is no line around anything.
        if line.len() > 1 && at == start
        {
            lines.push(line);
        }
        else if line.len() == 1
        {
            onward.remove(&start);
        }
    }
    return lines;
}

/// The line, which ends where it begins, without the corners at which it goes
/// straight on.
fn without_straight_corners(line: Vec<Place>) -> Vec<Place>
{
    let mut kept: Vec<Place> = Vec::with_capacity(line.len());
    for place in line
    {
        while let [.., before, last] = kept.as_slice()
            && goes_straight(*before, *last, place)
        {
            kept.pop();
        }
        kept.push(place);
    }
    // It began in the middle of a side.
    if let [_, second, .., before, last] = kept.as_slice()
        && kept.len() > 4
        && goes_straight(*before, *last, *second)
    {
        let before = *before;
        kept.pop();
        if let Some(first) = kept.first_mut()
        {
            *first = before;
        }
    }
    return kept;
}

fn goes_straight(from: Place, over: Place, to: Place) -> bool
{
    let whole = Side { from, to };
    let length = whole.length();
    if length <= 0.0
    {
        return false;
    }
    let (along, beside) = whole.seen_from(over);
    return (0.0..=1.0).contains(&along) && beside.abs() <= length * SAME_PLACE;
}

/// Cut the ground into pieces, one flat strip after the other: between two
/// corners of the boundary no two of its lines meet.
fn pieces(sides: &[Side], near: f64) -> Vec<[Place; 4]>
{
    let mut heights: Vec<f64> = sides.iter().flat_map(|side| return [side.from, side.to]).map(|[_, y]| return y).collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup_by(|next, last| return *next - *last <= near);
    let mut pieces = Vec::new();
    for (low, high) in heights.iter().copied().zip(heights.iter().copied().skip(1))
    {
        let middle = f64::midpoint(low, high);
        let mut crossing: Vec<&Side> = sides.iter().filter(|side| {
            let ([_, from], [_, to]) = (side.from, side.to);
            return (from < middle) != (to < middle);
        }).collect();
        crossing.sort_by(|one, other| return one.across_at(middle).total_cmp(&other.across_at(middle)));
        for pair in crossing.chunks(2)
        {
            if let [left, right] = pair
            {
                pieces.push([[left.across_at(low), low], [right.across_at(low), low], [right.across_at(high), high], [left.across_at(high), high]]);
            }
        }
    }
    return pieces;
}

#[cfg(test)]
mod tests;
