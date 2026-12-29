//! The boundaries of the cities and districts: of those that were picked, with what
//! is left to do in them, or of all at once.

use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use std::time::Duration;
use super::closed_line::closed_line;
use super::hover_card::named_and_more;
use super::lettering::name_inks;
use super::mark_motion::drawn_part;
use super::super::super::theme;
use super::super::super::window::{MapLook, OutlinedArea, ShownMap};
use crate::capabilities::world_map::MapMarker;

/// How wide the line is around a district and around a region, and the dark or
/// bright edge that parts it from the map.
const LINE: f32 = 2.4;
const REGION_LINE: f32 = 3.6;
const EDGE: f32 = 3.4;
const EDGE_DENSITY: f32 = 0.62;

/// The same where all boundaries are shown: they are there to be found, and leave
/// the map to be read.
const FAINT_LINE: f32 = 1.1;
const FAINT_REGION_LINE: f32 = 2.4;
const FAINT_EDGE: f32 = 2.6;
const FAINT: f32 = 0.9;
/// They have some of the blue of the ground in them: many a map has white streets.
const FAINT_BLUE: f32 = 0.45;

/// What lies on the ground of a picked place: a colour that is seen on white blocks
/// as well as on dark ones. A district that is picked within its city has both on
/// it, and stands out from the rest of the city.
const GROUND: Color32 = Color32::from_rgb(64, 146, 255);
const REGION_TINT: f32 = 0.18;
const TINT: f32 = 0.27;
const POINTED_TINT: f32 = 0.16;

/// When to look again for boundaries that are still worked out.
const NOT_YET: Duration = Duration::from_millis(80);

/// A line that goes around this much of the picture both ways is the end of the map,
/// and no boundary to look at.
const WHOLE_MAP: f32 = 0.75;

/// How many places the note names.
const NAMED_PLACES: usize = 8;

/// Which boundaries are drawn beside those of the picked places.
#[derive(Clone, Copy, Default)]
pub(super) struct BoundaryChoice<'n>
{
    pub(super) is_all: bool,
    /// The place whose ground the pointer is on, when that is worth showing.
    pub(super) pointed: Option<&'n str>,
    /// The ground of the picked places keeps its colour, which says something already.
    pub(super) is_untinted: bool,
}

/// One closed line, and how it is drawn.
struct Line
{
    points: Vec<Pos2>,
    width: f32,
    edge: f32,
    ink: Color32,
    strength: f32,
}

/// Draw the ground of the places and the lines around them.
pub(super) fn draw_boundaries(painter: &egui::Painter, map: &ShownMap, picked: &[OutlinedArea], (placed, look): (Rect, MapLook), choice: BoundaryChoice<'_>)
{
    let [ink, edge] = name_inks(look);
    let mut lines: Vec<Line> = Vec::new();
    let all = painter.ctx().animate_bool(egui::Id::new("map_all_boundaries"), choice.is_all);
    if (all > 0.0 || choice.pointed.is_some()) && !map.has_all_boundaries()
    {
        painter.ctx().request_repaint_after(NOT_YET);
    }
    if all > 0.0
    {
        let ink = theme::mixed(ink, GROUND, FAINT_BLUE);
        for area in map.boundaries()
        {
            let width = if area.is_region { FAINT_REGION_LINE } else { FAINT_LINE };
            lines.extend(lines_of(painter, area, placed).map(|points| return Line { points, width, edge: FAINT_EDGE, ink, strength: all * FAINT }));
        }
    }
    let is_picked = |name: &str| return picked.iter().any(|area| return area.name == name);
    if let Some(area) = choice.pointed.filter(|name| return !is_picked(name)).and_then(|name| return map.boundaries().iter().find(|area| return area.name == name))
    {
        draw_ground(painter, area, placed, GROUND.gamma_multiply(POINTED_TINT));
        lines.extend(lines_of(painter, area, placed).map(|points| return Line { points, width: LINE, edge: FAINT_EDGE, ink, strength: FAINT }));
    }
    // The line of a city lies below those of the districts in it.
    let (regions, districts): (Vec<&OutlinedArea>, Vec<&OutlinedArea>) = picked.iter().partition(|area| return area.is_region);
    for area in regions.into_iter().chain(districts)
    {
        let shown = drawn_part(painter.ctx(), egui::Id::new(("map_boundary", &area.name)), &area.name);
        let (width, tint) = if area.is_region { (REGION_LINE, REGION_TINT) } else { (LINE, TINT) };
        if !choice.is_untinted
        {
            draw_ground(painter, area, placed, GROUND.gamma_multiply(tint * shown));
        }
        lines.extend(lines_of(painter, area, placed).map(|points| return Line { points, width, edge: EDGE, ink, strength: shown }));
    }
    // Neighbours share their sides, so the edges of all lie below every line.
    for line in &lines
    {
        let stroke = Stroke::new(line.width + line.edge, edge.gamma_multiply(EDGE_DENSITY * line.strength));
        painter.add(closed_line(&line.points, stroke));
    }
    for line in lines
    {
        painter.add(closed_line(&line.points, Stroke::new(line.width, line.ink.gamma_multiply(line.strength))));
    }
}

/// The lines around an area as they lie on the screen, those that can be seen.
pub(super) fn lines_of<'a>(painter: &egui::Painter, area: &'a OutlinedArea, placed: Rect) -> impl Iterator<Item = Vec<Pos2>> + use<'a>
{
    let seen = painter.clip_rect();
    // Each ends where it begins.
    let on_screen = move |line: &Vec<Pos2>| return line.iter().skip(1).map(|place| return placed.lerp_inside(place.to_vec2())).collect::<Vec<Pos2>>();
    let is_boundary = |line: &&Vec<Pos2>| return Rect::from_points(line).size().min_elem() < WHOLE_MAP;
    return area.lines.iter().filter(is_boundary).map(on_screen).filter(move |line| return Rect::from_points(line).intersects(seen));
}

pub(super) fn draw_ground(painter: &egui::Painter, area: &OutlinedArea, placed: Rect, tint: Color32)
{
    let mut ground = egui::Mesh::default();
    for piece in &area.pieces
    {
        let corners = piece.map(|corner| return placed.lerp_inside(corner.to_vec2()));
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
}

/// How much is done in all the places of these names together.
pub(super) fn done_in_places(map: &ShownMap, names: &[&str]) -> String
{
    let inside = map.model.markers.iter().filter(|marker| return names.iter().any(|name| return lies_in(marker, name)));
    let tally = map.model.tally(inside);
    return match (tally.total, tally.missing)
    {
        (0, _) => "nothing on this map lies here".to_string(),
        (total, 0) if tally.done == total => format!("all {total} done"),
        (total, _) => format!("{} of {total} done", tally.done),
    };
}

/// What the picked places are called and how much is done there: all together, and
/// each by itself.
pub(super) fn boundary_note(map: &ShownMap, areas: &[OutlinedArea]) -> String
{
    let done_in = |areas: &[OutlinedArea]| {
        let names: Vec<&str> = areas.iter().map(|area| return area.name.as_str()).collect();
        return done_in_places(map, &names);
    };
    let each = |area: &OutlinedArea| return format!("{}: {}", area.name, done_in(std::slice::from_ref(area)));
    if let [area] = areas
    {
        return each(area);
    }
    let (named, unnamed) = named_and_more(areas.len(), NAMED_PLACES);
    let together = done_in(areas);
    // In a city that holds the others nothing is added to what it says itself.
    let is_said = areas.iter().any(|area| return area.is_region && done_in(std::slice::from_ref(area)) == together);
    let mut lines: Vec<String> = (!is_said).then(|| return format!("{} places: {together}", areas.len())).into_iter().collect();
    lines.extend(areas.iter().take(named).map(each));
    if unnamed > 0
    {
        lines.push(format!("and {unnamed} more"));
    }
    return lines.join("\n");
}

fn lies_in(marker: &MapMarker, name: &str) -> bool
{
    return marker.area.as_deref() == Some(name) || marker.is_in_region(name);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::pos2;
    use super::super::super::super::window::sample_map;

    #[test]
    fn the_ground_is_tinted_once_and_the_line_closed()
    {
        let corners = [pos2(0.2, 0.2), pos2(0.6, 0.2), pos2(0.6, 0.6), pos2(0.2, 0.6)];
        let line = corners.iter().chain(corners.first()).copied().collect();
        let area = OutlinedArea { name: "Harbour".to_string(), is_region: false, lines: vec![line], pieces: vec![corners] };
        let map = sample_map();
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0));
        let context = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let output = context.run(input, |context| {
            let painter = context.layer_painter(egui::LayerId::background());
            draw_boundaries(&painter, &map, std::slice::from_ref(&area), (screen, MapLook::Original), BoundaryChoice::default());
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

    #[test]
    fn several_places_are_counted_together_and_each_by_itself()
    {
        let mut map = sample_map();
        for (marker, area) in map.model.markers.iter_mut().zip(["Harbour", "Harbour", "Market"])
        {
            marker.area = Some(area.to_string());
        }
        let place = |name: &str| return OutlinedArea { name: name.to_string(), is_region: false, lines: Vec::new(), pieces: Vec::new() };
        let alone = boundary_note(&map, &[place("Harbour")]);
        assert!(alone.starts_with("Harbour: ") && !alone.contains('\n'), "{alone}");
        let together = boundary_note(&map, &[place("Harbour"), place("Market")]);
        let lines: Vec<&str> = together.lines().collect();
        assert_eq!(lines.len(), 3, "{together}");
        assert!(lines.first().is_some_and(|line| return line.starts_with("2 places")), "{together}");
        assert_eq!(lines.get(1), Some(&alone.as_str()));
        let many: Vec<OutlinedArea> = (0..20).map(|_| return place("Market")).collect();
        assert!(boundary_note(&map, &many).lines().count() < 12, "the note leaves room for the map");
    }
}
