//! Where the land of a map ends. The games give their areas as boxes that reach far
//! out over the water; on the map an area ends at the coast, as the land it is does.

use eframe::egui::{Color32, ColorImage, Pos2, Rect, pos2};
use std::collections::HashMap;
use super::area_part::AreaPart;
use super::turf_border::clockwise;

/// The longer side of the grid on which the land is known is no more than this.
pub(super) const LONGEST_SIDE: usize = 2048;

/// What differs by no more than this from the colour of the open sea is water.
const WATER_REACH: u8 = 12;

/// A sea that is as much more blue than red as this has a tint by which water is known.
const BLUE_SEA: i16 = 16;

/// Grey land can be a little blue; water is so at least by this much.
const LEAST_BLUENESS: i16 = 10;

/// Land that is narrower than this share of the grid's longer side is a bridge, a
/// pier or a rock, which would only fray the coast.
const NARROW_SHARE: f32 = 0.006;

/// How far the line of a coast is smoothed, in cells.
const SMOOTHED: usize = 2;

/// An area with less water than this share of it is left as the game has it.
const LEAST_WATER: f32 = 0.02;

/// A piece of land smaller than this share of the grid is left out.
const LEAST_GROUND: f32 = 0.000_2;

/// How far a line may be from where it was, in cells, so that it needs few corners.
const LINE_REACH: f32 = 0.4;

/// The land and the water of a map in small cells.
pub(crate) struct Coast
{
    width: usize,
    height: usize,
    is_land: Vec<bool>,
}

impl Coast
{
    /// The water is what the colour of the `sea` reaches from the sides of the
    /// picture, under every bridge. None where that is nothing or everything.
    pub(super) fn find(picture: &ColorImage, sea: Color32) -> Option<Self>
    {
        let [width, height] = picture.size;
        let is_solid = dry_cells(picture, sea);
        let mut is_land = vec![true; is_solid.len()];
        let (last_column, last_row) = (width.checked_sub(1)?, height.checked_sub(1)?);
        let sides = (0..width).flat_map(|x| return [(x, 0), (x, last_row)]).chain((0..height).flat_map(|y| return [(0, y), (last_column, y)]));
        let mut reached: Vec<(usize, usize)> = sides.collect();
        while let Some((x, y)) = reached.pop()
        {
            let index = y.saturating_mul(width).saturating_add(x);
            let Some(land) = is_land.get_mut(index).filter(|land| return **land) else
            {
                continue;
            };
            if is_solid.get(index) != Some(&false)
            {
                continue;
            }
            *land = false;
            let beside = [(x.checked_sub(1), Some(y)), (x.checked_add(1), Some(y)), (Some(x), y.checked_sub(1)), (Some(x), y.checked_add(1))];
            for (x, y) in beside
            {
                if let (Some(x), Some(y)) = (x.filter(|x| return *x < width), y.filter(|y| return *y < height))
                {
                    reached.push((x, y));
                }
            }
        }
        let has_both = is_land.contains(&true) && is_land.contains(&false);
        return has_both.then_some(Self { width, height, is_land });
    }

    /// An area as far as there is land. Its places are 0 to 1 on both axes of the
    /// picture, and each of its `grounds` has the lines around it and around what is
    /// cut out of it. None for an area without water, which stays as the game has it,
    /// and for one without land.
    fn ashore(&self, grounds: &[&[Vec<Pos2>]]) -> Option<Vec<Land>>
    {
        let part = self.part_with(grounds)?;
        let mut inside = vec![0.0_f32; part.width.saturating_mul(part.height)];
        for ground in grounds
        {
            for (cell, value) in inside.iter_mut().zip(self.depth_in(part, ground))
            {
                *cell = cell.max(value);
            }
        }
        let is_land = self.land_of(part);
        let count = |is_wanted: &dyn Fn(bool) -> bool| {
            let cells = inside.iter().zip(&is_land).filter(|(depth, land)| return **depth > HALF && is_wanted(**land));
            // cast: allow a grid has at most a few million cells
            return cells.count() as f32;
        };
        let (all, water) = (count(&|_| return true), count(&|land| return !land));
        if water <= all * LEAST_WATER
        {
            return None;
        }
        let land: Vec<f32> = is_land.iter().map(|land| return if *land { 1.0 } else { 0.0 }).collect();
        let smooth = spread(&spread(&land, part.width, SMOOTHED), part.width, SMOOTHED);
        let both: Vec<f32> = smooth.iter().zip(&inside).map(|(land, depth)| return land.min(*depth)).collect();
        // cast: allow a grid has at most a few million cells
        let least = self.is_land.len() as f32 * LEAST_GROUND;
        let lines = lines_around(&both, part.width).into_iter().filter(|line| return twice_surface(line).abs() / 2.0 >= least);
        let (around, holes): (Vec<_>, Vec<_>) = lines.partition(|line| return twice_surface(line) > 0.0);
        let mut pieces: Vec<Land> = around.iter().map(|line| return Land { line: self.on_picture(&with_fewer_corners(line), part), holes: Vec::new() }).collect();
        for hole in holes
        {
            let hole = self.on_picture(&with_fewer_corners(&hole), part);
            let around = pieces.iter_mut().find(|piece| return hole.first().is_some_and(|corner| return surrounds(&piece.line, *corner)));
            if let Some(piece) = around
            {
                piece.holes.push(hole);
            }
        }
        return (!pieces.is_empty()).then_some(pieces);
    }

    /// The cells that the grounds reach, and as many around them as a line is
    /// smoothed over.
    fn part_with(&self, grounds: &[&[Vec<Pos2>]]) -> Option<GridPart>
    {
        let bounds = grounds.iter().copied().flatten().flatten().fold(Rect::NOTHING, |bounds, corner| return bounds.union(Rect::from_min_max(*corner, *corner)));
        let around = SMOOTHED.saturating_mul(2).saturating_add(1);
        let cells = |from: f32, to: f32, side: usize| {
            // cast: allow a side has at most a few thousand cells, and a place beyond it is its end
            let [from, to] = [from, to].map(|place| return (place.clamp(0.0, 1.0) * side as f32) as usize);
            let first = from.saturating_sub(around);
            return (first, to.saturating_add(around).min(side).saturating_sub(first));
        };
        let ((left, width), (top, height)) = (cells(bounds.min.x, bounds.max.x, self.width), cells(bounds.min.y, bounds.max.y, self.height));
        return (bounds.is_positive() && width > 0 && height > 0).then_some(GridPart { left, top, width, height });
    }

    fn land_of(&self, part: GridPart) -> Vec<bool>
    {
        let rows = self.is_land.chunks_exact(self.width.max(1)).skip(part.top).take(part.height);
        return rows.flat_map(|row| return row.iter().skip(part.left).take(part.width).copied()).collect();
    }

    fn on_picture(&self, line: &[Pos2], part: GridPart) -> Vec<Pos2>
    {
        // cast: allow a side has at most a few thousand cells
        let ([width, height], [left, top]) = ([self.width as f32, self.height as f32], [part.left as f32, part.top as f32]);
        return line.iter().map(|corner| return pos2((left + corner.x + 0.5) / width, (top + corner.y + 0.5) / height)).collect();
    }

    /// How deep in a ground the middle of each cell of a part lies: [`HALF`] on its
    /// lines, 1 inside of them and 0 outside. Close to a line it grows evenly, so that
    /// the line is found again where it was.
    fn depth_in(&self, part: GridPart, ground: &[Vec<Pos2>]) -> Vec<f32>
    {
        // cast: allow a side has at most a few thousand cells
        let ([width, height], [left, top]) = ([self.width as f32, self.height as f32], [part.left as f32, part.top as f32]);
        let on_grid = |place: &Pos2| return pos2(place.x * width - left - 0.5, place.y * height - top - 0.5);
        let lines: Vec<Vec<Pos2>> = ground.iter().map(|line| return line.iter().map(on_grid).collect()).collect();
        let sides: Vec<(Pos2, Pos2)> = lines.iter().flat_map(|line| return line.iter().copied().zip(line.iter().copied().cycle().skip(1))).collect();
        let mut away = vec![1.0_f32; part.width.saturating_mul(part.height)];
        for (from, to) in &sides
        {
            // cast: allow a side has at most a few thousand cells
            let steps = from.distance(*to).ceil().max(1.0) as usize;
            for step in 0..=steps
            {
                // cast: allow a side has at most a few thousand cells
                let at = from.lerp(*to, step as f32 / steps as f32);
                for (x, y) in cells_near(at, part)
                {
                    // cast: allow a side has at most a few thousand cells
                    let cell = pos2(x as f32, y as f32);
                    if let Some(away) = away.get_mut(y.saturating_mul(part.width).saturating_add(x))
                    {
                        *away = away.min(distance_to_line(cell, *from, *to));
                    }
                }
            }
        }
        let mut depth = Vec::with_capacity(away.len());
        for (row, away) in away.chunks_exact(part.width.max(1)).enumerate()
        {
            // cast: allow a side has at most a few thousand cells
            let y = row as f32;
            let crossing = |(one, two): &(Pos2, Pos2)| {
                return ((one.y <= y) != (two.y <= y)).then(|| return one.x + (y - one.y) / (two.y - one.y) * (two.x - one.x));
            };
            let mut crossings: Vec<f32> = sides.iter().filter_map(crossing).collect();
            crossings.sort_by(f32::total_cmp);
            let mut passed = crossings.iter().peekable();
            let mut is_inside = false;
            for (column, away) in away.iter().enumerate()
            {
                // cast: allow a side has at most a few thousand cells
                while passed.next_if(|crossing| return **crossing <= column as f32).is_some()
                {
                    is_inside = !is_inside;
                }
                let inwards = if is_inside { *away } else { -away };
                depth.push((HALF + JOINED + inwards).clamp(0.0, 1.0));
            }
        }
        return depth;
    }
}

/// The cells no more than two from a place, as column and row.
fn cells_near(at: Pos2, part: GridPart) -> impl Iterator<Item = (usize, usize)>
{
    let around = |at: f32, side: usize| {
        // cast: allow a side has at most a few thousand cells, and a place beyond it is its end
        let [from, to] = [at - 1.5, at + 2.5].map(|end| return (end.max(0.0) as usize).min(side));
        return from..to;
    };
    let columns = around(at.x, part.width);
    return around(at.y, part.height).flat_map(move |y| return columns.clone().map(move |x| return (x, y)));
}

/// One piece of land that belongs to an area.
#[derive(Clone, Debug, PartialEq)]
struct Land
{
    /// The land lies on the right of its sides.
    line: Vec<Pos2>,
    /// The water in it, and what belongs to another area.
    holes: Vec<Vec<Pos2>>,
}

impl Land
{
    /// One line around all of it: a cut leads to each hole, once there and once back.
    fn cut_open(&self) -> Vec<Pos2>
    {
        let mut line = self.line.clone();
        for hole in &self.holes
        {
            let ends = line.iter().enumerate().flat_map(|(index, corner)| {
                return hole.iter().enumerate().map(move |(other, corner_of_hole)| return (corner.distance_sq(*corner_of_hole), index, other));
            });
            let Some((_, index, other)) = ends.min_by(|one, two| return one.0.total_cmp(&two.0)) else
            {
                continue;
            };
            let around_hole = hole.iter().cycle().skip(other).take(hole.len().saturating_add(1));
            let back = line.get(index).into_iter();
            let added: Vec<Pos2> = around_hole.chain(back).copied().collect();
            let after = index.saturating_add(1).min(line.len());
            line.splice(after..after, added);
        }
        return line;
    }
}

/// Whether a place is inside of a closed line.
fn surrounds(line: &[Pos2], place: Pos2) -> bool
{
    let sides = line.iter().zip(line.iter().cycle().skip(1));
    let crossed = sides.filter(|(one, two)| {
        return (one.y <= place.y) != (two.y <= place.y) && one.x + (place.y - one.y) / (two.y - one.y) * (two.x - one.x) > place.x;
    });
    return crossed.count() % 2 == 1;
}

/// Some rows and columns of the grid.
#[derive(Clone, Copy)]
struct GridPart
{
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

/// An area in the pieces that are drawn: up to the coast, or as the outlines are where
/// the map has none. The ground of each lies on the right of its sides.
pub(super) fn parts_ashore(coast: Option<&Coast>, outlines: Vec<Vec<Pos2>>) -> Vec<AreaPart>
{
    let grounds: Vec<&[Vec<Pos2>]> = outlines.iter().map(std::slice::from_ref).collect();
    let ashore = coast.and_then(|coast| return coast.ashore(&grounds));
    let lines = ashore.map_or(outlines, |pieces| return pieces.into_iter().map(|piece| return piece.line).collect());
    return lines.into_iter().map(clockwise).filter_map(AreaPart::new).collect();
}

/// The lines around a place and around what is cut out of it, up to the coast, and its
/// ground in triangles. None where they stay as they are.
pub(super) fn outline_ashore(coast: &Coast, lines: &[Vec<Pos2>]) -> Option<(Vec<Vec<Pos2>>, Vec<[Pos2; 3]>)>
{
    let pieces = coast.ashore(&[lines])?;
    let ground = pieces.iter().filter_map(|piece| return AreaPart::new(piece.cut_open())).flat_map(|part| return part.in_triangles()).collect();
    let lines = pieces.into_iter().flat_map(|piece| return std::iter::once(piece.line).chain(piece.holes)).collect();
    return Some((lines, ground));
}

fn is_alike(one: Color32, other: Color32) -> bool
{
    return one.to_array().into_iter().zip(other.to_array()).all(|(one, other)| return one.abs_diff(other) <= WATER_REACH);
}

/// How much more blue than red a colour is. Water is, deep or shallow; streets, roofs and
/// meadows are not.
fn blueness(color: Color32) -> i16
{
    return i16::from(color.b()).saturating_sub(i16::from(color.r()));
}

/// Whether a colour is water on a map with this `sea`. Many maps draw it lighter along the
/// coast or darker far out, but always in the same tint. A black or grey sea has none, and
/// only its own colour is water.
fn is_water(color: Color32, sea: Color32) -> bool
{
    let least = blueness(sea).saturating_mul(9).checked_div(20).unwrap_or_default().max(LEAST_BLUENESS);
    return is_alike(color, sea) || (blueness(sea) >= BLUE_SEA && blueness(color) >= least);
}

/// The cells that are not water, without bridges and piers. Lakes are water too.
pub(super) fn dry_cells(picture: &ColorImage, sea: Color32) -> Vec<bool>
{
    let [width, height] = picture.size;
    let looks_dry: Vec<bool> = picture.pixels.iter().map(|pixel| return !is_water(*pixel, sea)).collect();
    // cast: allow a side has at most a few thousand cells
    let narrow = (width.max(height) as f32 * NARROW_SHARE / 2.0) as usize;
    return without_narrow(&looks_dry, width, narrow);
}

/// The land without what a square of `reach` cells to each side does not fit on.
fn without_narrow(is_land: &[bool], width: usize, reach: usize) -> Vec<bool>
{
    let as_share = |cells: &[bool]| return cells.iter().map(|land| return if *land { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
    // One cell of a square, as a share of it.
    // cast: allow the square is a few cells wide
    let cell = 1.0 / (reach as f32 * 2.0 + 1.0).powi(2);
    let has_room: Vec<bool> = spread(&as_share(is_land), width, reach).iter().map(|share| return *share > 1.0 - cell / 2.0).collect();
    let near_room = spread(&as_share(&has_room), width, reach);
    return near_room.iter().zip(is_land).map(|(share, land)| return *land && *share > cell / 2.0).collect();
}

/// Each cell as the average of the square around it, of `reach` cells to each side.
/// Beyond the grid is nothing.
fn spread(cells: &[f32], width: usize, reach: usize) -> Vec<f32>
{
    let height = cells.len().checked_div(width).unwrap_or(0);
    let across = turned(&spread_rows(cells, width, reach), width);
    return turned(&spread_rows(&across, height, reach), height);
}

fn spread_rows(cells: &[f32], width: usize, reach: usize) -> Vec<f32>
{
    // cast: allow the square is a few cells wide
    let share = 1.0 / (reach as f32 * 2.0 + 1.0);
    let mut spread = Vec::with_capacity(cells.len());
    for row in cells.chunks_exact(width.max(1))
    {
        let mut sum: f32 = row.iter().take(reach).sum();
        for index in 0..row.len()
        {
            let coming = row.get(index.saturating_add(reach)).copied().unwrap_or(0.0);
            let gone = index.checked_sub(reach.saturating_add(1)).and_then(|index| return row.get(index)).copied().unwrap_or(0.0);
            sum += coming - gone;
            spread.push(sum * share);
        }
    }
    return spread;
}

/// The same cells with rows for columns.
fn turned(cells: &[f32], width: usize) -> Vec<f32>
{
    let rows: Vec<&[f32]> = cells.chunks_exact(width.max(1)).collect();
    return (0..width).flat_map(|column| return rows.iter().map(move |row| return row.get(column).copied().unwrap_or(0.0))).collect();
}

/// Where a cell counts as part of what is outlined.
const HALF: f32 = 0.5;

/// Grounds that share a side are one, so each reaches this much of a cell over it.
const JOINED: f32 = 0.02;

/// The lines around everything above [`HALF`], which lies on the right of each. Every
/// line leads back to where it begins, and its places are cells.
fn lines_around(cells: &[f32], width: usize) -> Vec<Vec<Pos2>>
{
    let height = cells.len().checked_div(width).unwrap_or(0);
    let at = |x: Option<usize>, y: Option<usize>| {
        let cell = x.zip(y).filter(|(x, _)| return *x < width);
        return cell.and_then(|(x, y)| return cells.get(y.saturating_mul(width).saturating_add(x)).copied()).unwrap_or(0.0);
    };
    // Between four cells lie four sides: the upper, the right, the lower and the left.
    // Each has a number, and a place where the line goes through it.
    let mut next: HashMap<[usize; 3], ([usize; 3], Pos2)> = HashMap::new();
    let mut starts: Vec<[usize; 3]> = Vec::new();
    for y in 0..=height
    {
        for x in 0..=width
        {
            let (left, up) = (x.checked_sub(1), y.checked_sub(1));
            let corners = [at(left, up), at(Some(x), up), at(Some(x), Some(y)), at(left, Some(y))];
            let is_in = corners.map(|value| return value > HALF);
            if is_in == [true; 4] || is_in == [false; 4]
            {
                continue;
            }
            let sides = [[x, y, 0], [x.saturating_add(1), y, 1], [x, y.saturating_add(1), 0], [x, y, 1]];
            for (from, to) in crossed_sides(is_in)
            {
                let (Some(from_side), Some(to_side)) = (sides.get(from), sides.get(to)) else
                {
                    continue;
                };
                next.insert(*from_side, (*to_side, crossing(corners, from, [x, y])));
                starts.push(*from_side);
            }
        }
    }
    let mut lines = Vec::new();
    for start in starts
    {
        let mut line = Vec::new();
        let mut side = start;
        while let Some((after, place)) = next.remove(&side)
        {
            line.push(place);
            side = after;
        }
        if line.len() >= 3
        {
            lines.push(line);
        }
    }
    return lines;
}

/// Through which sides a line comes and goes between four cells, given clockwise from
/// the upper left: one line for each run of them that is in.
fn crossed_sides(is_in: [bool; 4]) -> impl Iterator<Item = (usize, usize)>
{
    let at = move |index: usize| return is_in.get(index % 4).copied().unwrap_or(false);
    // A side has the number of the cell before it.
    let ends = (0..4).filter(move |index| return at(*index) && !at(index.saturating_add(1)));
    return ends.map(move |end| {
        // Three back is one before, on a round of four.
        let mut before = end.saturating_add(3) % 4;
        while at(before)
        {
            before = before.saturating_add(3) % 4;
        }
        return (end, before);
    });
}

/// Where on a side the value between its two cells is [`HALF`].
fn crossing(corners: [f32; 4], side: usize, [x, y]: [usize; 2]) -> Pos2
{
    let value = |index: usize| return corners.get(index % 4).copied().unwrap_or(0.0);
    let (one, two) = (value(side), value(side.saturating_add(1)));
    let along = if (two - one).abs() < f32::EPSILON { HALF } else { ((HALF - one) / (two - one)).clamp(0.0, 1.0) };
    // cast: allow a side has at most a few thousand cells
    let (left, top) = (x as f32 - 1.0, y as f32 - 1.0);
    return match side
    {
        0 => pos2(left + along, top),
        1 => pos2(left + 1.0, top + along),
        2 => pos2(left + 1.0 - along, top + 1.0),
        _ => pos2(left, top + 1.0 - along),
    };
}

/// Twice the ground that a closed line surrounds, below zero where that lies on the
/// left of it: a hole.
fn twice_surface(line: &[Pos2]) -> f32
{
    return line.iter().zip(line.iter().cycle().skip(1)).map(|(one, two)| return one.x * two.y - two.x * one.y).sum();
}

/// The same closed line with only the corners it needs to stay within [`LINE_REACH`].
fn with_fewer_corners(line: &[Pos2]) -> Vec<Pos2>
{
    let Some(first) = line.first() else
    {
        return Vec::new();
    };
    let farthest = line.iter().enumerate().max_by(|(_, one), (_, two)| return one.distance_sq(*first).total_cmp(&two.distance_sq(*first)));
    let farthest = farthest.map_or(0, |(index, _)| return index);
    let mut is_kept = vec![false; line.len()];
    let mut open = vec![(0, farthest), (farthest, line.len())];
    let at = |index: usize| return line.get(index).unwrap_or(first);
    while let Some((from, to)) = open.pop()
    {
        if let Some(kept) = is_kept.get_mut(from)
        {
            *kept = true;
        }
        let between = from.saturating_add(1)..to;
        let away = between.map(|index| return (index, distance_to_line(*at(index), *at(from), *at(to))));
        let farthest = away.max_by(|(_, one), (_, two)| return one.total_cmp(two));
        if let Some((index, _)) = farthest.filter(|(_, away)| return *away > LINE_REACH)
        {
            open.extend([(from, index), (index, to)]);
        }
    }
    return line.iter().zip(is_kept).filter_map(|(corner, is_kept)| return is_kept.then_some(*corner)).collect();
}

/// How far a place is from the way between two others.
fn distance_to_line(place: Pos2, from: Pos2, to: Pos2) -> f32
{
    let length_sq = from.distance_sq(to);
    if length_sq < f32::EPSILON
    {
        return place.distance(from);
    }
    let along = ((place.x - from.x) * (to.x - from.x) + (place.y - from.y) * (to.y - from.y)) / length_sq;
    return place.distance(from.lerp(to, along.clamp(0.0, 1.0)));
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests
{
    use super::*;

    const SEA: Color32 = Color32::from_rgb(110, 140, 180);
    const LAND: Color32 = Color32::from_rgb(60, 110, 40);
    const SIDE: usize = 400;

    /// A round island of 100 cells around the middle, a bridge from it to the right
    /// side, and a lake of the sea's colour in it.
    fn island() -> Coast
    {
        let mut picture = ColorImage::new([SIDE, SIDE], SEA);
        for (index, pixel) in picture.pixels.iter_mut().enumerate()
        {
            // cast: allow a few hundred cells
            let place = pos2((index % SIDE) as f32, index.div_euclid(SIDE) as f32);
            let away = place.distance(pos2(200.0, 200.0));
            let is_bridge = place.x > 200.0 && (place.y - 200.0).abs() < 1.0;
            if (away <= 100.0 && away > 20.0) || is_bridge
            {
                *pixel = LAND;
            }
        }
        return Coast::find(&picture, SEA).expect("land and water");
    }

    fn outline(area: Rect) -> Vec<Pos2>
    {
        return vec![area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom()];
    }

    /// The pieces of land in some boxes that belong together.
    fn ashore(coast: &Coast, areas: &[Rect]) -> Option<Vec<Land>>
    {
        let outlines: Vec<Vec<Pos2>> = areas.iter().map(|area| return outline(*area)).collect();
        let grounds: Vec<&[Vec<Pos2>]> = outlines.iter().map(std::slice::from_ref).collect();
        return coast.ashore(&grounds);
    }

    #[test]
    fn water_is_known_by_its_tint_whether_deep_or_shallow()
    {
        let sea = Color32::from_rgb(57, 74, 79);
        let [shallow, foam, street, roof, meadow] = [[144, 160, 168], [208, 214, 220], [176, 176, 176], [28, 28, 34], [100, 120, 80]].map(|[red, green, blue]| return Color32::from_rgb(red, green, blue));
        assert_eq!([sea, shallow, foam].map(|color| return is_water(color, sea)), [true; 3]);
        assert_eq!([street, roof, meadow].map(|color| return is_water(color, sea)), [false; 3]);
        // A strong blue asks for more than a hint of it.
        assert!(!is_water(shallow, Color32::from_rgb(20, 60, 160)));
        // A black sea has no tint, and what is a little blue on such a map is a park or a roof.
        assert_eq!([Color32::BLACK, shallow].map(|color| return is_water(color, Color32::BLACK)), [true, false]);
    }

    #[test]
    fn an_area_ends_at_the_coast()
    {
        let all = ashore(&island(), &[Rect::from_min_max(pos2(0.05, 0.05), pos2(0.95, 0.95))]).expect("land in it");
        assert_eq!(all.len(), 1, "one island, and neither the bridge nor the lake");
        let line = &all.first().expect("an island").line;
        let middle = pos2(0.5 + 0.5 / 400.0, 0.5 + 0.5 / 400.0);
        for corner in line
        {
            let away = corner.distance(middle) * 400.0;
            assert!((away - 100.0).abs() < 1.6, "{away} cells from the middle");
        }
        assert!(line.len() < 90, "{} corners", line.len());
        assert!(twice_surface(line) > 0.0, "the land lies on the right");
    }

    #[test]
    fn the_sea_goes_on_under_a_bridge()
    {
        // Land to the left and to the right, and a bridge between that cuts off a bay.
        let mut picture = ColorImage::new([SIDE, SIDE], SEA);
        for (index, pixel) in picture.pixels.iter_mut().enumerate()
        {
            let (x, y) = (index % SIDE, index.div_euclid(SIDE));
            if !(100..300).contains(&x) || y > 350 || y == 200
            {
                *pixel = LAND;
            }
        }
        let coast = Coast::find(&picture, SEA).expect("land and water");
        let is_land = |x: usize, y: usize| return coast.is_land.get(y * SIDE + x).copied();
        assert_eq!([is_land(200, 100), is_land(200, 200), is_land(200, 300)], [Some(false); 3]);
        assert_eq!([is_land(50, 200), is_land(200, 380), is_land(350, 200)], [Some(true); 3]);
    }

    #[test]
    fn where_an_area_ends_on_land_it_ends_there()
    {
        let west = ashore(&island(), &[Rect::from_min_max(pos2(0.0, 0.0), pos2(0.4712, 1.0))]).expect("land in it");
        let line = &west.first().expect("a part of the island").line;
        let part = Rect::from_points(line);
        assert!((part.right() - 0.4712).abs() < 0.000_2 && (part.left() - 0.25).abs() < 0.004, "{part:?}");
        // The line in the land stays straight up to the coast.
        let upper = line.iter().filter(|corner| return (corner.x - part.right()).abs() < 0.000_2).map(|corner| return corner.y).fold(1.0, f32::min);
        assert!((upper - 0.25).abs() < 0.012, "{upper}");
    }

    #[test]
    fn grounds_that_share_a_side_are_one()
    {
        let halves = [Rect::from_min_max(pos2(0.0, 0.0), pos2(0.45, 1.0)), Rect::from_min_max(pos2(0.45, 0.0), pos2(1.0, 1.0))];
        assert_eq!(ashore(&island(), &halves).expect("land in it").len(), 1);
    }

    #[test]
    fn what_is_cut_out_of_a_place_stays_out_of_it()
    {
        let lines = [outline(Rect::from_min_max(pos2(0.05, 0.05), pos2(0.95, 0.95))), outline(Rect::from_min_max(pos2(0.35, 0.4), pos2(0.45, 0.5)))];
        let (drawn, ground) = outline_ashore(&island(), &lines).expect("land in it");
        assert_eq!(drawn.len(), 2, "the coast and the hole");
        let surface = |[one, two, three]: &[Pos2; 3]| return twice_surface(&[*one, *two, *three]).abs() / 2.0;
        let covered: f32 = ground.iter().map(surface).sum();
        let island = std::f32::consts::PI * 0.25 * 0.25;
        assert!((covered - (island - 0.01)).abs() < 0.002, "{covered}");
        assert!(ground.iter().all(|triangle| return !surrounds(triangle, pos2(0.4, 0.45))));
    }

    #[test]
    fn an_area_without_water_or_without_land_stays_as_it_is()
    {
        let coast = island();
        assert_eq!(ashore(&coast, &[Rect::from_min_max(pos2(0.4, 0.4), pos2(0.6, 0.6))]), None, "on land, over the lake");
        assert_eq!(ashore(&coast, &[Rect::from_min_max(pos2(0.0, 0.0), pos2(0.2, 0.2))]), None, "on the water");
    }

    #[test]
    fn a_picture_of_nothing_but_land_or_water_has_no_coast()
    {
        assert!(Coast::find(&ColorImage::new([64, 64], SEA), SEA).is_none());
        assert!(Coast::find(&ColorImage::new([64, 64], LAND), SEA).is_none());
    }

    #[test]
    fn two_pieces_that_touch_at_a_corner_have_a_line_each()
    {
        let cells = [1.0, 0.0, 0.0, 1.0];
        let lines = lines_around(&cells, 2);
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| return line.len() == 4 && twice_surface(line) > 0.0), "{lines:?}");
    }
}
