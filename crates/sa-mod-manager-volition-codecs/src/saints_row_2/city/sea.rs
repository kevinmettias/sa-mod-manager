//! The sea around the city, and how the ground goes on below it.

use sa_mod_manager_map_drawing::{Corner, MapDrawing};

use super::own_map::{OwnMap, SQUARES, mixed, square_corner};

/// How high the sea lies. The coast is where the game's own map has it at this height.
pub(in super::super) const SEA_LEVEL: f32 = -6.5;
/// Below everything the city stands on.
const SEA_FLOOR: f32 = -200.0;
/// How far down the ground is made out through the water.
const CLEAR_DEPTH: f32 = 2.5;
/// How much of the sea's colour the ground has right below the water, so that the
/// coast is a line.
const SURFACE_SHARE: f32 = 0.45;
/// Ground that lies deeper looks like the sea.
pub(super) const LAST_DEPTH: f32 = 9.0;

/// How many squares the sea is drawn in at a time where there is nothing else.
const PATCH: usize = 16;
/// How far the sea goes on below the land, in squares. The picture's coast is not as
/// exact as that of the shapes.
const BELOW_LAND: usize = 3;
/// What is smaller than this many squares is no land.
const LEAST_LAND: usize = 1500;

/// The sea where the game's own map has some. What is open after that is inland, where
/// the picture below the shapes fits better.
pub(super) fn sea(map: OwnMap<'_>) -> MapDrawing
{
    let map = &map.without_specks(LEAST_LAND);
    let mut drawing = MapDrawing::default();
    let is_sea = |column: usize, row: usize| return map.has_sea(column, row, BELOW_LAND);
    for top in (0..SQUARES).step_by(PATCH)
    {
        for left in (0..SQUARES).step_by(PATCH)
        {
            let (right, bottom) = (left.saturating_add(PATCH), top.saturating_add(PATCH));
            if (top..bottom).all(|row| return (left..right).all(|column| return is_sea(column, row)))
            {
                rectangle(&mut drawing, map, [left, top, right, bottom]);
                continue;
            }
            for row in top..bottom
            {
                let mut from = left;
                while let Some(start) = (from..right).find(|column| return is_sea(*column, row))
                {
                    let end = (start..right).find(|column| return !is_sea(*column, row)).unwrap_or(right);
                    rectangle(&mut drawing, map, [start, row, end, row.saturating_add(1)]);
                    from = end;
                }
            }
        }
    }
    return drawing;
}

fn rectangle(drawing: &mut MapDrawing, map: &OwnMap<'_>, [left, top, right, bottom]: [usize; 4])
{
    let first = u32::try_from(drawing.corners.len()).unwrap_or(u32::MAX);
    for (column, row) in [(left, top), (right, top), (left, bottom), (right, bottom)]
    {
        let place = square_corner(column, row);
        drawing.corners.push(Corner { place, color: rounded(map.sea_color(place)) });
        drawing.heights.push(SEA_FLOOR);
    }
    let [second, third, fourth] = [1, 2, 3].map(|after| return first.saturating_add(after));
    drawing.triangles.extend([[first, second, third], [third, second, fourth]]);
}

/// The colour of ground that lies `depth` below the water.
pub(super) fn under_water(ground: [f32; 3], sea: [f32; 3], depth: f32) -> [f32; 3]
{
    let share = SURFACE_SHARE + (1.0 - SURFACE_SHARE) * (1.0 - (-depth.max(0.0) / CLEAR_DEPTH).exp());
    return mixed(ground, sea, share);
}

/// A triangle in the parts above and below the water. Each part has three or four
/// corners in their order, or none.
pub(super) fn parts_at_the_water(corners: [[f32; 3]; 3]) -> [Vec<[f32; 3]>; 2]
{
    let [first, second, third] = corners;
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for [from, to] in [[first, second], [second, third], [third, first]]
    {
        let (start, end) = (from[1] - SEA_LEVEL, to[1] - SEA_LEVEL);
        if start >= 0.0 { above.push(from) } else { below.push(from) }
        if (start >= 0.0) != (end >= 0.0)
        {
            let share = start / (start - end);
            let coast = [from[0] + (to[0] - from[0]) * share, SEA_LEVEL, from[2] + (to[2] - from[2]) * share];
            above.push(coast);
            below.push(coast);
        }
    }
    return [above, below];
}

/// A colour in whole numbers.
pub(super) fn rounded(color: [f32; 3]) -> [u8; 3]
{
    // cast: allow a colour is between 0 and 255
    return color.map(|channel| return channel.round().clamp(0.0, 255.0) as u8);
}
