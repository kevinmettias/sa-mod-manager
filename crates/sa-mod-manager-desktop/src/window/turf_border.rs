//! Where the ground of a gang ends. A gang holds many small territories beside each
//! other, and a border around every one of them would hide who has what: only the
//! sides with other ground behind them are a border.

use eframe::egui::{Pos2, pos2, vec2};
use super::area_part::AreaPart;

/// Territories whose sides are no further apart than this share of the picture lie
/// beside each other: some leave a road between them.
const BESIDE: f32 = 0.003;

/// One line along the edge of a gang's ground, which lies on the right of it. Its
/// places are 0 to 1 on both axes of the picture.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GroundBorder
{
    pub(crate) line: Vec<Pos2>,
    /// It leads all around a territory that stands alone.
    pub(crate) is_closed: bool,
}

/// A side of a territory, or a part of one, and whether other ground is behind it.
struct Side
{
    from: Pos2,
    to: Pos2,
    is_border: bool,
}

/// The borders of a territory, whose gang holds the `others` as well.
pub(super) fn borders_of(part: &AreaPart, others: &[&AreaPart]) -> Vec<GroundBorder>
{
    let corners = clockwise(part.corners.clone());
    let near: Vec<&AreaPart> = others.iter().copied().filter(|other| return other.bounds.expand(BESIDE).intersects(part.bounds)).collect();
    let mut sides: Vec<Side> = Vec::new();
    for (from, to) in corners.iter().zip(corners.iter().cycle().skip(1))
    {
        push_side(&mut sides, [*from, *to], &near);
    }
    // To begin behind a side that is none, so no border is cut in two.
    let Some(first) = sides.iter().position(|side| return !side.is_border) else
    {
        return vec![GroundBorder { line: corners, is_closed: true }];
    };
    sides.rotate_left(first);
    let mut borders: Vec<GroundBorder> = Vec::new();
    let mut goes_on = false;
    for side in sides
    {
        if !side.is_border
        {
            goes_on = false;
            continue;
        }
        match borders.last_mut().filter(|_| return goes_on)
        {
            Some(border) => border.line.push(side.to),
            None => borders.push(GroundBorder { line: vec![side.from, side.to], is_closed: false }),
        }
        goes_on = true;
    }
    return borders;
}

/// Cut one side where a territory beside it begins or ends.
fn push_side(sides: &mut Vec<Side>, [from, to]: [Pos2; 2], near: &[&AreaPart])
{
    let length = from.distance(to);
    if length < f32::EPSILON
    {
        return;
    }
    let along = vec2((to.x - from.x) / length, (to.y - from.y) / length);
    let outward = vec2(along.y, -along.x);
    let mut cuts = vec![0.0, length];
    for corner in near.iter().flat_map(|other| return &other.corners)
    {
        let away = vec2(corner.x - from.x, corner.y - from.y);
        let at = away.dot(along);
        if at > 0.0 && at < length && away.dot(outward).abs() <= BESIDE
        {
            cuts.push(at);
        }
    }
    cuts.sort_by(f32::total_cmp);
    for (start, end) in cuts.iter().zip(cuts.iter().skip(1)).filter(|(start, end)| return *end - *start > f32::EPSILON)
    {
        let middle = from.lerp(to, f32::midpoint(*start, *end) / length);
        let behind = pos2(middle.x + outward.x * BESIDE, middle.y + outward.y * BESIDE);
        let is_border = !near.iter().any(|other| return other.holds_place(behind));
        sides.push(Side { from: from.lerp(to, *start / length), to: from.lerp(to, *end / length), is_border });
    }
}

/// The corners in the order in which the ground lies on the right of every side.
pub(super) fn clockwise(mut corners: Vec<Pos2>) -> Vec<Pos2>
{
    let next = corners.iter().cycle().skip(1);
    let twice_surface: f32 = corners.iter().zip(next).map(|(one, two)| return one.x * two.y - two.x * one.y).sum();
    if twice_surface < 0.0
    {
        corners.reverse();
    }
    return corners;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::Rect;

    fn square(left: f32, top: f32, side: f32) -> AreaPart
    {
        let area = Rect::from_min_size(pos2(left, top), vec2(side, side));
        return AreaPart::new(vec![area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom()]).expect("a square");
    }

    fn length(borders: &[GroundBorder]) -> f32
    {
        let sides = borders.iter().flat_map(|border| return border.line.windows(2));
        return sides.map(|pair| return pair.first().zip(pair.last()).map_or(0.0, |(from, to)| return from.distance(*to))).sum();
    }

    #[test]
    fn a_territory_that_stands_alone_has_a_border_all_around()
    {
        let alone = square(0.4, 0.4, 0.1);
        let borders = borders_of(&alone, &[&square(0.8, 0.8, 0.1)]);
        assert_eq!(borders, [GroundBorder { line: alone.corners, is_closed: true }]);
    }

    #[test]
    fn the_ground_lies_on_the_right_whichever_way_the_corners_go_round()
    {
        let one_way = square(0.4, 0.4, 0.2).corners;
        let other_way: Vec<Pos2> = one_way.iter().rev().copied().collect();
        assert_eq!(clockwise(one_way.clone()), one_way);
        assert_eq!(clockwise(other_way), one_way);
    }

    #[test]
    fn there_is_no_border_between_two_territories_of_one_gang()
    {
        // The second begins a road further on, and only half as high.
        let (large, small) = (square(0.2, 0.2, 0.2), square(0.402, 0.2, 0.1));
        let of_large = borders_of(&large, &[&small]);
        assert_eq!(of_large.len(), 1, "one line around the rest: {of_large:?}");
        assert!(of_large.iter().all(|border| return !border.is_closed));
        assert!((length(&of_large) - 0.7).abs() < 0.005, "all but the half of one side: {}", length(&of_large));
        let of_small = borders_of(&small, &[&large]);
        assert!((length(&of_small) - 0.3).abs() < 0.005, "all but the side beside the large one: {}", length(&of_small));
    }

    #[test]
    fn a_territory_in_the_middle_of_others_has_none()
    {
        let middle = square(0.4, 0.4, 0.1);
        let around = [square(0.3, 0.4, 0.1), square(0.5, 0.4, 0.1), square(0.4, 0.3, 0.1), square(0.4, 0.5, 0.1)];
        assert!(borders_of(&middle, &around.each_ref()).is_empty());
    }
}
