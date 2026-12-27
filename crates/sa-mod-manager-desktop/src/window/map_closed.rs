//! The closed areas as they lie on the picture, cut into triangles: an outline
//! has any shape, and the screen only fills triangles.

use eframe::egui::{Pos2, Rect, pos2};
use super::map_panel::ShownMap;
use crate::capabilities::world_map::ClosedArea;
use std::sync::Arc;

/// One closed area on the picture, whose places are 0 to 1 on both axes.
pub(crate) struct ClosedShape
{
    pub(crate) area: Arc<ClosedArea>,
    pub(crate) parts: Vec<ClosedPart>,
    pub(crate) barriers: Vec<Pos2>,
}

pub(crate) struct ClosedPart
{
    pub(crate) corners: Vec<Pos2>,
    /// The places of three corners each.
    pub(crate) triangles: Vec<[u32; 3]>,
    pub(crate) bounds: Rect,
    /// Where its name is written: well inside of it.
    pub(crate) middle: Pos2,
}

impl ClosedPart
{
    fn new(corners: Vec<Pos2>) -> Option<Self>
    {
        let triangles = triangles_of(&corners);
        if triangles.is_empty()
        {
            return None;
        }
        let bounds = Rect::from_points(&corners);
        let middle = inner_middle(&corners, &triangles);
        return Some(Self { corners, triangles, bounds, middle });
    }
}

/// The shapes of everything that is closed in the save that is shown.
pub(super) fn closed_shapes(map: &ShownMap) -> Vec<ClosedShape>
{
    let place = |world: &[f64; 2]| return map.place_of(*world);
    return map
        .model
        .closed
        .iter()
        .map(|area| {
            let outlines = area.outlines.iter().map(|outline| return outline.iter().filter_map(place).collect::<Vec<Pos2>>());
            return ClosedShape {
                area: area.clone(),
                parts: outlines.filter_map(ClosedPart::new).collect(),
                barriers: area.barriers.iter().filter_map(place).collect(),
            };
        })
        .collect();
}

/// Twice the surface of a triangle, below zero when it turns the other way.
fn turn(from: Pos2, over: Pos2, to: Pos2) -> f32
{
    return (over.x - from.x) * (to.y - from.y) - (over.y - from.y) * (to.x - from.x);
}

/// Cut a simple polygon into triangles, one ear after the other.
fn triangles_of(corners: &[Pos2]) -> Vec<[u32; 3]>
{
    let at = |index: usize| return corners.get(index).copied().unwrap_or_default();
    let mut left: Vec<usize> = Vec::with_capacity(corners.len());
    for (index, corner) in corners.iter().enumerate()
    {
        // The same place twice in a row makes no side.
        if left.last().is_none_or(|last| return at(*last) != *corner)
        {
            left.push(index);
        }
    }
    let surface: f32 = left.iter().zip(left.iter().cycle().skip(1)).map(|(from, to)| return turn(Pos2::ZERO, at(*from), at(*to))).sum();
    let mut triangles = Vec::new();
    while left.len() >= 3
    {
        let count = left.len();
        let ear = (0..count).find(|middle| {
            let around = [middle.checked_add(count).and_then(|sum| return sum.checked_sub(1)), Some(*middle), middle.checked_add(1)];
            let [Some(before), Some(corner), Some(after)] =
                around.map(|place| return place.and_then(|place| return left.get(place.checked_rem(count)?).copied()))
            else
            {
                return false;
            };
            let (from, over, to) = (at(before), at(corner), at(after));
            if turn(from, over, to) * surface < 0.0
            {
                return false;
            }
            return !left.iter().filter(|other| return ![before, corner, after].contains(other)).any(|other| {
                let point = at(*other);
                let sides = [turn(from, over, point), turn(over, to, point), turn(to, from, point)];
                return sides.iter().all(|side| return side * surface > 0.0);
            });
        });
        // An outline that crosses itself can have no ear; the rest stays empty.
        let Some(ear) = ear else
        {
            break;
        };
        let before = left.get(ear.checked_sub(1).unwrap_or(count.saturating_sub(1))).copied();
        let after = left.get(ear.saturating_add(1)).or(left.first()).copied();
        let corner = left.remove(ear);
        if let (Some(before), Some(after)) = (before, after)
        {
            let numbers = [before, corner, after].map(|index| return u32::try_from(index).unwrap_or(0));
            triangles.push(numbers);
        }
    }
    return triangles;
}

/// The middle of the surface, or of the largest triangle where the outline
/// bends around it.
fn inner_middle(corners: &[Pos2], triangles: &[[u32; 3]]) -> Pos2
{
    let at = |index: u32| return usize::try_from(index).ok().and_then(|index| return corners.get(index)).copied().unwrap_or_default();
    let weighed: Vec<(f32, Pos2, [Pos2; 3])> = triangles
        .iter()
        .map(|triangle| {
            let points = triangle.map(at);
            let [one, two, three] = points;
            let middle = pos2((one.x + two.x + three.x) / 3.0, (one.y + two.y + three.y) / 3.0);
            return (turn(one, two, three).abs(), middle, points);
        })
        .collect();
    let surface: f32 = weighed.iter().map(|(size, _, _)| return *size).sum();
    if surface <= 0.0
    {
        return at(0);
    }
    let middle = weighed.iter().fold(Pos2::ZERO, |sum, (size, middle, _)| {
        let share = size / surface;
        return pos2(sum.x + middle.x * share, sum.y + middle.y * share);
    });
    let holds = |points: &[Pos2; 3]| {
        let [one, two, three] = *points;
        let sides = [turn(one, two, middle), turn(two, three, middle), turn(three, one, middle)];
        return sides.iter().all(|side| return *side >= 0.0) || sides.iter().all(|side| return *side <= 0.0);
    };
    if weighed.iter().any(|(_, _, points)| return holds(points))
    {
        return middle;
    }
    let largest = weighed.iter().max_by(|(left, _, _), (right, _, _)| return left.total_cmp(right));
    return largest.map_or(middle, |(_, middle, _)| return *middle);
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn surface(corners: &[Pos2]) -> f32
    {
        let part = ClosedPart::new(corners.to_vec()).expect("it can be filled");
        return part
            .triangles
            .iter()
            .map(|triangle| {
                let [one, two, three] = triangle.map(|index| return *corners.get(usize::try_from(index).expect("an index")).expect("a corner"));
                return turn(one, two, three).abs() / 2.0;
            })
            .sum();
    }

    #[test]
    fn an_outline_of_any_shape_is_filled_once()
    {
        let square = [pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 4.0), pos2(0.0, 4.0)];
        assert!((surface(&square) - 16.0).abs() < 1e-4);
        // An L has a corner that points inwards; the other way around it is the same.
        let mut bent = vec![pos2(0.0, 0.0), pos2(4.0, 0.0), pos2(4.0, 1.0), pos2(1.0, 1.0), pos2(1.0, 4.0), pos2(0.0, 4.0)];
        assert!((surface(&bent) - 7.0).abs() < 1e-4);
        bent.reverse();
        assert!((surface(&bent) - 7.0).abs() < 1e-4);
    }

    #[test]
    fn the_name_is_written_inside_even_where_the_outline_bends()
    {
        // The middle of this long U lies outside of it.
        let corners = vec![
            pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(9.0, 10.0), pos2(9.0, 1.0), pos2(1.0, 1.0), pos2(1.0, 10.0),
            pos2(0.0, 10.0),
        ];
        let middle = ClosedPart::new(corners).expect("it can be filled").middle;
        let is_in_an_arm = middle.x < 1.0 || middle.x > 9.0 || middle.y < 1.0;
        assert!(is_in_an_arm, "{middle:?}");
    }

    #[test]
    fn a_line_or_a_place_twice_is_no_area_and_no_trouble()
    {
        assert!(ClosedPart::new(vec![pos2(0.0, 0.0), pos2(1.0, 1.0)]).is_none());
        let doubled = [pos2(0.0, 0.0), pos2(0.0, 0.0), pos2(2.0, 0.0), pos2(2.0, 2.0), pos2(2.0, 2.0), pos2(0.0, 2.0)];
        assert!((surface(&doubled) - 4.0).abs() < 1e-4);
    }
}
