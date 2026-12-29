//! What the pointer is on in the list beside the map: a ring round its place, or
//! a mark at the edge that points to it while the place is out of sight.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use super::mark_motion::beat;
use super::markers::look_of_marker;
use super::super::state_marks::Standing;
use super::super::super::theme::{self, colors};
use super::super::super::window::{MapPanelState, ShownMap};

/// How far the mark at the edge stays from it.
const EDGE: f32 = 34.0;

/// What the bar of a route takes at the lower edge.
const BAR_ROOM: f32 = 86.0;

/// Half the size of the plate at the edge, and of the badge on it.
const PLATE: f32 = 17.0;
const BADGE: f32 = 11.0;

/// `point_of` says where on the screen the mark of a place is or would be.
pub(super) fn draw_pointed(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, point_of: impl Fn(Pos2) -> Pos2, radius: f32)
{
    let marker = panel.pointed.as_ref().and_then(|key| return map.marker(key));
    let Some((marker, place)) = marker.and_then(|marker| return Some((marker, map.place(marker)?))) else
    {
        return;
    };
    let look = look_of_marker(map, marker);
    let point = point_of(place);
    let room = plate_room(painter.clip_rect(), panel.route.is_some());
    if painter.clip_rect().contains(point)
    {
        let ring = radius.max(BADGE) + 7.0;
        if let Some(part) = beat(painter.ctx(), egui::Id::new("map_pointed_beat"), (&marker.category, &marker.item_id))
        {
            let wave = Stroke::new(4.0 * (1.0 - part), Color32::WHITE.gamma_multiply(0.9 * (1.0 - part)));
            painter.circle_stroke(point, ring + part * 34.0, wave);
        }
        painter.circle_filled(point, ring + 2.0, Color32::from_black_alpha(150));
        painter.circle_stroke(point, ring, Stroke::new(3.5_f32, Color32::WHITE));
        look.paint_marker(painter, point, radius.max(BADGE), Standing::of(marker));
        return;
    }
    let (at, towards) = edge_point(room, point);
    let tip = pos2(at.x + towards.x * (PLATE + 9.0), at.y + towards.y * (PLATE + 9.0));
    let wing = |side: f32| {
        let (along, across) = (PLATE - 2.0, side * 9.0);
        return pos2(at.x + towards.x * along - towards.y * across, at.y + towards.y * along + towards.x * across);
    };
    painter.circle_filled(at, PLATE + 1.5, Color32::from_black_alpha(130));
    painter.add(egui::Shape::convex_polygon(vec![tip, wing(1.0), wing(-1.0)], Color32::WHITE, Stroke::NONE));
    painter.circle(at, PLATE, Color32::from_rgb(20, 24, 32), Stroke::new(2.0_f32, Color32::WHITE));
    look.paint_marker(painter, at, BADGE, Standing::of(marker));
}

/// The other way round: light up the row of what the pointer is on, on the map. Who looks
/// at the map sees it from the corner of the eye, so it has an edge as well.
pub(in super::super) fn light_row(ui: &egui::Ui, row: Rect)
{
    let colors = colors(ui);
    let edge = Stroke::new(1.0_f32, colors.accent.gamma_multiply(0.7));
    ui.painter().rect(row, egui::CornerRadius::same(theme::CONTROL_CORNER), colors.hovered, edge, egui::StrokeKind::Inside);
}

/// Where on the canvas a plate at the edge can be.
fn plate_room(canvas: Rect, has_route: bool) -> Rect
{
    let mut room = canvas.shrink(EDGE);
    if has_route
    {
        room.max.y -= BAR_ROOM;
    }
    return room;
}

/// What the mark of a place at `point` takes: its ring, or the plate that points to it.
pub(super) fn mark_room(canvas: Rect, has_route: bool, point: Pos2, radius: f32) -> Rect
{
    let (middle, reach) = if canvas.contains(point) { (point, radius.max(BADGE) + 9.0) } else { (edge_point(plate_room(canvas, has_route), point).0, PLATE + 9.0) };
    return Rect::from_center_size(middle, egui::Vec2::splat(reach * 2.0));
}

/// Where the straight line from the middle of `room` to a point outside leaves
/// it, and the direction it has there.
fn edge_point(room: Rect, point: Pos2) -> (Pos2, egui::Vec2)
{
    let middle = room.center();
    let way = vec2(point.x - middle.x, point.y - middle.y);
    let share = |half: f32, way: f32| return if way.abs() > f32::EPSILON { half / way.abs() } else { f32::INFINITY };
    let part = share(room.width() / 2.0, way.x).min(share(room.height() / 2.0, way.y)).clamp(0.0, 1.0);
    return (pos2(middle.x + way.x * part, middle.y + way.y * part), way.normalized());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_place_out_of_sight_is_pointed_to_from_the_edge()
    {
        let room = Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0));
        assert_eq!(edge_point(room, pos2(500.0, 50.0)), (pos2(200.0, 50.0), vec2(1.0, 0.0)));
        assert_eq!(edge_point(room, pos2(100.0, -450.0)), (pos2(100.0, 0.0), vec2(0.0, -1.0)));
        assert_eq!(edge_point(room, pos2(120.0, 60.0)).0, pos2(120.0, 60.0), "what is inside stays where it is");
        let (corner, _) = edge_point(room, pos2(1100.0, 1050.0));
        assert!(room.contains(corner), "{corner:?}");
    }
}
