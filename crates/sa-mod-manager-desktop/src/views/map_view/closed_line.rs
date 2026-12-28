//! A line around something on the map.
//!
//! A line that turns back sharply would end in a spike there, many times longer than
//! the line is wide. A coast has such corners where it meets the border of a district.

use eframe::egui::{Pos2, Shape, Stroke};

/// The cosine of the angle from which on a corner is cut off, 60 degrees: there the tip
/// reaches twice as far as the line is wide.
const SHARP: f32 = 0.5;

/// Draw a line around these corners, with the sharp ones cut off.
pub(super) fn closed_line(corners: &[Pos2], stroke: Stroke) -> Shape
{
    return Shape::closed_line(with_blunt_corners(corners, stroke.width / 2.0), stroke);
}

/// The corners, with two in place of each sharp one, at most this far from where it was.
fn with_blunt_corners(corners: &[Pos2], cut: f32) -> Vec<Pos2>
{
    let before = corners.iter().cycle().skip(corners.len().saturating_sub(1));
    let after = corners.iter().cycle().skip(1);
    let mut blunt = Vec::with_capacity(corners.len());
    for ((before, corner), after) in before.zip(corners).zip(after)
    {
        let (back, on) = (corner.distance(*before), corner.distance(*after));
        let between = (before.x - corner.x) * (after.x - corner.x) + (before.y - corner.y) * (after.y - corner.y);
        if between <= back * on * SHARP
        {
            blunt.push(*corner);
            continue;
        }
        // As far on both sides, or one of the two new corners would be sharp again. The
        // other end of a side may need its half of it.
        let cut = cut.min(back * 0.4).min(on * 0.4);
        blunt.push(corner.lerp(*before, cut / back));
        blunt.push(corner.lerp(*after, cut / on));
    }
    return blunt;
}

#[cfg(test)]
mod tests
{
    use eframe::egui::pos2;

    use super::*;

    #[test]
    fn a_box_keeps_its_corners()
    {
        let corners = [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 50.0), pos2(0.0, 50.0)];
        assert_eq!(with_blunt_corners(&corners, 2.0), corners);
    }

    #[test]
    fn a_sharp_corner_is_cut_off_close_to_where_it_was()
    {
        let tip = pos2(200.0, 0.0);
        let blunt = with_blunt_corners(&[pos2(0.0, -4.0), tip, pos2(0.0, 4.0)], 2.0);
        assert_eq!(blunt.len(), 4, "two in place of the tip: {blunt:?}");
        assert!(!blunt.contains(&tip));
        assert_eq!(blunt.iter().filter(|corner| return (corner.distance(tip) - 2.0).abs() < 0.01).count(), 2);
    }

    #[test]
    fn a_corner_with_a_short_side_is_blunt_as_well()
    {
        let corners = [pos2(0.0, -4.0), pos2(200.0, 0.0), pos2(199.0, 0.1), pos2(0.0, 4.0)];
        let blunt = with_blunt_corners(&corners, 3.0);
        assert_eq!(blunt.len(), 5, "{blunt:?}");
        assert_eq!(with_blunt_corners(&blunt, 3.0), blunt, "no sharp corner is left");
    }
}
