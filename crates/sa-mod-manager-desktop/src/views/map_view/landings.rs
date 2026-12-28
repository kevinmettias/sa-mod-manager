//! Where something ends: the landing of a jump, the goal of a ride, with the way
//! there. From afar only that of the marker in question is drawn, close by those of
//! all that is still to do.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::markers::look_of;
use crate::capabilities::world_map::{MapMarker, MarkerState};

/// A way shorter than this on the screen would lie under the mark it starts at.
const SHORTEST_WAY: f32 = 26.0;
/// A way longer than this goes across the map, and more of them than a few at once
/// hide it.
const LONGEST_OF_MANY: f32 = 220.0;
const FEW: usize = 3;
/// How strong a way is drawn that nobody asked for.
const UNASKED: f32 = 0.55;
const RING: f32 = 6.0;
const CASING: Color32 = Color32::from_black_alpha(150);

/// Draw the ways to the landings of what the map shows, under the marks.
pub(super) fn draw_landings(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, placed: Rect, asked: Option<usize>, radius: f32)
{
    let is_asked = |index: usize, marker: &MapMarker| {
        return asked == Some(index) || [&panel.selected, &panel.pointed].into_iter().flatten().any(|key| return key.is(marker));
    };
    let mut ways = Vec::new();
    for (index, marker) in map.model.markers.iter().enumerate()
    {
        let Some((start, end)) = marker.world.zip(marker.end) else
        {
            continue;
        };
        let [Some(start), Some(end)] = [start, end].map(|world| return map.place_of(world)) else
        {
            continue;
        };
        let [start, end] = [start, end].map(|point| return placed.lerp_inside(point.to_vec2()));
        let is_asked = is_asked(index, marker);
        let is_long_enough = is_asked || start.distance(end) >= SHORTEST_WAY.max(radius * 2.5);
        let in_view = painter.clip_rect().intersects(Rect::from_two_pos(start, end));
        let is_to_do = marker.state != MarkerState::Done && panel.shows(map, marker);
        if is_long_enough && in_view && (is_asked || is_to_do)
        {
            ways.push(Way { marker, from: start, to: end, is_asked });
        }
    }
    for way in without_a_tangle(ways)
    {
        let ink = look_of(map, &way.marker.category).color;
        draw_way(painter, [way.from, way.to], if way.is_asked { ink } else { ink.gamma_multiply(UNASKED) }, radius);
    }
}

#[derive(Clone, Copy)]
struct Way<'m>
{
    marker: &'m MapMarker,
    from: Pos2,
    to: Pos2,
    is_asked: bool,
}

impl Way<'_>
{
    fn is_across_the_map(&self) -> bool
    {
        return !self.is_asked && self.from.distance(self.to) > LONGEST_OF_MANY;
    }
}

/// The ways to draw: many long ones at once are left out, as they cross each other
/// and what lies under them.
fn without_a_tangle(mut ways: Vec<Way<'_>>) -> Vec<Way<'_>>
{
    if ways.iter().filter(|way| return way.is_across_the_map()).count() > FEW
    {
        ways.retain(|way| return !way.is_across_the_map());
    }
    return ways;
}

/// A bow from the edge of the mark to the landing, with a ring around that.
fn draw_way(painter: &egui::Painter, [start, end]: [Pos2; 2], ink: Color32, radius: f32)
{
    let way = start.distance(end);
    if way > radius + RING
    {
        let (from, to) = (start.lerp(end, radius / way), end.lerp(start, RING / way));
        // It bends to the side, so the way there and one back are told apart.
        let bend = (from.distance(to) * 0.14).min(40.0) / way;
        let middle = from.lerp(to, 0.5);
        let top = pos2(middle.x + (end.y - start.y) * bend, middle.y - (end.x - start.x) * bend);
        let bow = |stroke: Stroke| {
            return egui::epaint::QuadraticBezierShape::from_points_stroke([from, top, to], false, Color32::TRANSPARENT, stroke);
        };
        painter.add(bow(Stroke::new(4.5_f32, CASING)));
        painter.add(bow(Stroke::new(2.0_f32, ink)));
        painter.add(arrow_head(to, vec2(to.x - top.x, to.y - top.y).normalized(), ink));
    }
    painter.circle_stroke(end, RING, Stroke::new(4.5_f32, CASING));
    painter.circle_stroke(end, RING, Stroke::new(2.0_f32, ink));
    painter.circle_filled(end, 2.0, ink);
}

fn arrow_head(tip: Pos2, along: egui::Vec2, ink: Color32) -> Shape
{
    let wing = |side: f32| return pos2(tip.x - along.x * 9.0 - along.y * side, tip.y - along.y * 9.0 + along.x * side);
    return Shape::convex_polygon(vec![tip, wing(4.5), wing(-4.5)], ink, Stroke::new(1.0_f32, CASING));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn many_ways_across_the_map_are_left_out()
    {
        let map = sample_map();
        let marker = map.model.markers.first().expect("the sample has markers");
        let way = |length: f32, is_asked: bool| return Way { marker, from: pos2(0.0, 0.0), to: pos2(length, 0.0), is_asked };
        let left = |ways: Vec<Way<'_>>| return without_a_tangle(ways).iter().map(|way| return way.to.x).collect::<Vec<_>>();
        assert_eq!(left(vec![way(300.0, false), way(60.0, false)]), [300.0, 60.0], "a few long ones are no tangle");
        let mut many = vec![way(300.0, false); 5];
        many.extend([way(60.0, false), way(400.0, true)]);
        assert_eq!(left(many), [60.0, 400.0], "the short ones stay, and what was asked for");
    }
}
