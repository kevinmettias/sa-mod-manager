//! What the pointer is on in the list beside the map: a ring round its place, or
//! a mark at the edge that points to it while the place is out of sight. And the
//! district that the search went to, framed for a moment.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};
use super::mark_motion::beat;
use super::markers::look_of;
use super::super::state_marks::Standing;
use super::super::super::window::{MapPanelState, ShownMap};

/// How far the mark at the edge stays from it.
const EDGE: f32 = 34.0;

/// What the bar of a route takes at the lower edge.
const BAR_ROOM: f32 = 86.0;

/// Half the size of the plate at the edge, and of the badge on it.
const PLATE: f32 = 17.0;
const BADGE: f32 = 11.0;

/// How far the frame of a district stays from what is in it.
const FRAME_ROOM: f32 = 10.0;

/// Frame the district that was gone to. The frame goes when it has beaten.
pub(super) fn draw_district(painter: &egui::Painter, panel: &MapPanelState, placed: Rect)
{
    let Some(part) = panel.district_shown else
    {
        return;
    };
    let Some(beat) = beat(painter.ctx(), egui::Id::new("map_district_beat"), panel.district_visits) else
    {
        return;
    };
    let area = Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2())).expand(FRAME_ROOM);
    let strength = 1.0 - beat;
    let corner = egui::CornerRadius::same(10);
    let shade = Stroke::new(7.0_f32, Color32::from_black_alpha(150).gamma_multiply(strength));
    painter.rect_stroke(area, corner, shade, egui::StrokeKind::Middle);
    let line = Stroke::new(3.0_f32, Color32::WHITE.gamma_multiply(strength));
    painter.rect(area, corner, Color32::WHITE.gamma_multiply(0.10 * strength), line, egui::StrokeKind::Middle);
}

pub(super) fn draw_pointed(painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, placed: Rect, radius: f32)
{
    let marker = panel.pointed.as_ref().and_then(|key| return map.marker(key));
    let Some((marker, place)) = marker.and_then(|marker| return Some((marker, map.place(marker)?))) else
    {
        return;
    };
    let look = look_of(map, &marker.category);
    let point = placed.lerp_inside(place.to_vec2());
    let mut room = painter.clip_rect().shrink(EDGE);
    if panel.route.is_some()
    {
        room.max.y -= BAR_ROOM;
    }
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
