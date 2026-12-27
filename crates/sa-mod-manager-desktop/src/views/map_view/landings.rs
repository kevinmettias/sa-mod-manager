//! Where something ends: the landing of a jump, with the way there. From afar only
//! that of the marker in question is drawn, close by those of all of them.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, pos2, vec2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::markers::look_of;
use crate::capabilities::world_map::MapMarker;

/// A way shorter than this on the screen would lie under the mark it starts at.
const SHORTEST_WAY: f32 = 26.0;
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
        if is_long_enough && in_view && (is_asked || panel.shows(map, marker))
        {
            let ink = look_of(map, &marker.category).color;
            draw_way(painter, [start, end], if is_asked { ink } else { ink.gamma_multiply(UNASKED) }, radius);
        }
    }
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
