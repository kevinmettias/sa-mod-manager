//! The boundary of the city or district whose name was clicked, and what is left
//! to do in it.

use eframe::egui::{self, Pos2, Rect, Stroke};
use super::lettering::name_inks;
use super::mark_motion::drawn_part;
use super::super::super::window::{MapLook, OutlinedArea, ShownMap};

/// How wide the line is, and the dark or bright edge that parts it from the map.
const LINE: f32 = 2.6;
const EDGE: f32 = 6.0;
const EDGE_DENSITY: f32 = 0.62;

/// How much of the colour lies on the ground inside.
const TINT: f32 = 0.13;

/// Draw the ground of the area and the line around it.
pub(super) fn draw_boundary(painter: &egui::Painter, area: &OutlinedArea, placed: Rect, look: MapLook)
{
    let shown = drawn_part(painter.ctx(), egui::Id::new("map_boundary"), &area.name);
    let [ink, edge] = name_inks(look).map(|color| return color.gamma_multiply(shown));
    let on_screen = |place: &Pos2| return placed.lerp_inside(place.to_vec2());
    let mut ground = egui::Mesh::default();
    let tint = ink.gamma_multiply(TINT);
    for piece in &area.pieces
    {
        let corners = piece.map(|corner| return on_screen(&corner));
        if !Rect::from_points(&corners).intersects(painter.clip_rect())
        {
            continue;
        }
        let first = u32::try_from(ground.vertices.len()).unwrap_or(u32::MAX);
        for corner in corners
        {
            ground.colored_vertex(corner, tint);
        }
        let [one, two, three, four] = [0, 1, 2, 3].map(|corner| return first.saturating_add(corner));
        ground.add_triangle(one, two, three);
        ground.add_triangle(one, three, four);
    }
    painter.add(ground);
    let lines: Vec<Vec<Pos2>> = area.lines.iter().map(|line| return line.iter().skip(1).map(on_screen).collect()).collect();
    for stroke in [Stroke::new(EDGE, edge.gamma_multiply(EDGE_DENSITY)), Stroke::new(LINE, ink)]
    {
        for line in &lines
        {
            painter.add(egui::Shape::closed_line(line.clone(), stroke));
        }
    }
}

/// What the area is called and how much is done there.
pub(super) fn boundary_note(map: &ShownMap, area: &OutlinedArea) -> String
{
    let name = area.name.as_str();
    let inside = map.model.markers.iter().filter(|marker| return marker.area.as_deref() == Some(name) || marker.is_in_region(name));
    let tally = map.model.tally(inside);
    return match (tally.total, tally.missing)
    {
        (0, _) => format!("{name}: nothing on this map lies here"),
        (total, 0) if tally.done == total => format!("{name}: all {total} done"),
        (total, _) => format!("{name}: {} of {total} done", tally.done),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::pos2;

    #[test]
    fn the_ground_is_tinted_once_and_the_line_closed()
    {
        let corners = [pos2(0.2, 0.2), pos2(0.6, 0.2), pos2(0.6, 0.6), pos2(0.2, 0.6)];
        let line = corners.iter().chain(corners.first()).copied().collect();
        let area = OutlinedArea { name: "Harbour".to_string(), lines: vec![line], pieces: vec![corners] };
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0));
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = context.layer_painter(egui::LayerId::background());
            draw_boundary(&painter, &area, screen, MapLook::Original);
        });
        let shapes: Vec<&egui::Shape> = output.shapes.iter().map(|shape| return &shape.shape).collect();
        let [egui::Shape::Mesh(ground), egui::Shape::Path(edge), egui::Shape::Path(line)] = shapes.as_slice() else
        {
            panic!("the ground, the edge and the line, not {}", shapes.len());
        };
        assert_eq!((ground.vertices.len(), ground.indices.len()), (4, 6));
        assert!(edge.closed && line.closed && line.points.len() == 4, "{:?}", line.points);
        assert_eq!(area.part(), Rect::from_min_max(pos2(0.2, 0.2), pos2(0.6, 0.6)));
    }
}
