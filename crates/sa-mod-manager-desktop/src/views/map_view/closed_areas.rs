//! The parts of the map where the player is hunted or cannot go yet: a tint in
//! the colour of how bad it is, the barriers on the roads, and a word on each.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, pos2, vec2};
use super::super::icons::Icon;
use super::super::super::theme::{self, colors};
use super::super::super::window::{ClosedPart, ClosedShape};
use crate::capabilities::world_map::{ClosedArea, Danger};

const RED: Color32 = Color32::from_rgb(232, 66, 72);
const ORANGE: Color32 = Color32::from_rgb(242, 137, 48);
const YELLOW: Color32 = Color32::from_rgb(238, 203, 66);

/// How much of the colour lies over the map.
const TINT: f32 = 0.24;
const EDGE: f32 = 0.85;

/// A part narrower than this on the screen has no word on it.
const NARROWEST_NAMED: f32 = 190.0;

const LABEL_PLATE: Color32 = Color32::from_rgba_premultiplied(15, 18, 24, 225);
const LABEL_TEXT: Color32 = Color32::from_rgb(240, 243, 248);

/// Half the size of a barrier's mark.
const BARRIER: f32 = 5.5;

pub(super) fn danger_color(danger: Danger) -> Color32
{
    return match danger
    {
        Danger::Barred => RED,
        Danger::Police => ORANGE,
        Danger::Caution => YELLOW,
    };
}

/// What the colour means, for the legend.
pub(super) fn danger_word(danger: Danger) -> &'static str
{
    return match danger
    {
        Danger::Barred => "Closed: roads barred, police at once",
        Danger::Police => "Guarded: three wanted stars or more",
        Danger::Caution => "Watched: a wanted star or two",
    };
}

pub(super) fn draw_closed_areas(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect)
{
    for shape in shapes
    {
        let color = danger_color(shape.area.danger);
        for part in seen_parts(painter, shape, placed)
        {
            draw_part(painter, part, placed, color);
        }
    }
}

fn seen_parts<'s>(painter: &egui::Painter, shape: &'s ClosedShape, placed: Rect) -> impl Iterator<Item = &'s ClosedPart>
{
    let screen = painter.clip_rect();
    return shape.parts.iter().filter(move |part| return on_screen(placed, part.bounds).intersects(screen));
}

fn on_screen(placed: Rect, part: Rect) -> Rect
{
    return Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
}

fn draw_part(painter: &egui::Painter, part: &ClosedPart, placed: Rect, color: Color32)
{
    let points: Vec<Pos2> = part.corners.iter().map(|corner| return placed.lerp_inside(corner.to_vec2())).collect();
    let mut tint = egui::Mesh::default();
    for point in &points
    {
        tint.colored_vertex(*point, color.gamma_multiply(TINT));
    }
    for [one, two, three] in &part.triangles
    {
        tint.add_triangle(*one, *two, *three);
    }
    painter.add(tint);
    painter.add(egui::Shape::closed_line(points, Stroke::new(1.6_f32, color.gamma_multiply(EDGE))));
}

/// The barriers, and a word on every part that is large enough. They lie over
/// the names of the districts and under the markers.
pub(super) fn draw_closed_labels(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect)
{
    for shape in shapes
    {
        let color = danger_color(shape.area.danger);
        for barrier in &shape.barriers
        {
            draw_barrier(painter, placed.lerp_inside(barrier.to_vec2()), color);
        }
        for part in seen_parts(painter, shape, placed).filter(|part| return on_screen(placed, part.bounds).width() >= NARROWEST_NAMED)
        {
            draw_label(painter, placed.lerp_inside(part.middle.to_vec2()), color, &label_of(&shape.area));
        }
    }
}

/// What stands on the map: `San Fierro is closed until “The Green Sabre”`.
fn label_of(area: &ClosedArea) -> String
{
    return match area.danger
    {
        Danger::Barred => format!("{} is closed {}", area.name, area.end_in_words()),
        Danger::Police | Danger::Caution if area.until.is_some() => format!("{}: police {}", area.name, area.end_in_words()),
        Danger::Police | Danger::Caution => format!("{}: always guarded", area.name),
    };
}

fn draw_label(painter: &egui::Painter, middle: Pos2, color: Color32, text: &str)
{
    let font = theme::strong_font(&painter.ctx().style(), theme::SMALL_SIZE);
    let galley = painter.layout_no_wrap(text.to_string(), font, LABEL_TEXT);
    let size = vec2(galley.size().x + 38.0, galley.size().y + 10.0);
    let plate = Rect::from_center_size(middle, size);
    painter.rect(plate, CornerRadius::same(12), LABEL_PLATE, Stroke::new(1.2_f32, color), egui::StrokeKind::Inside);
    Icon::Warning.paint(painter, pos2(plate.left() + 16.0, plate.center().y), 14.0, color);
    painter.galley(pos2(plate.left() + 28.0, plate.center().y - galley.size().y / 2.0), galley, LABEL_TEXT);
}

/// The sign for no entry.
fn draw_barrier(painter: &egui::Painter, point: Pos2, color: Color32)
{
    if !painter.clip_rect().expand(BARRIER).contains(point)
    {
        return;
    }
    painter.circle(point, BARRIER, color, Stroke::new(1.2_f32, Color32::WHITE));
    painter.rect_filled(Rect::from_center_size(point, vec2(BARRIER * 1.15, 2.2)), 0.5, Color32::WHITE);
}

/// What happens in an area and for how long, on a card or in a hint.
pub(super) fn closed_strip(ui: &mut egui::Ui, area: &ClosedArea)
{
    let color = danger_color(area.danger);
    let ground = theme::mixed(colors(ui).surface, color, 0.16);
    let frame = egui::Frame::new()
        .fill(ground)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.6)))
        .corner_radius(CornerRadius::same(theme::CONTROL_CORNER))
        .inner_margin(egui::Margin::symmetric(9, 6));
    frame.show(ui, |ui| {
        ui.horizontal_top(|ui| {
            Icon::Warning.show(ui, 15.0, color);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(theme::strong(ui, label_of(area), theme::SMALL_SIZE + 0.5)).wrap());
                ui.add(egui::Label::new(theme::muted(ui, sentence(&area.effect_in_words()))).wrap());
                if let Some(note) = &area.note
                {
                    ui.add(egui::Label::new(theme::muted(ui, note)).wrap());
                }
            });
        });
    });
}

/// The words with a capital at their start and a dot at their end.
fn sentence(words: &str) -> String
{
    let mut letters = words.chars();
    let first: String = letters.next().map(|letter| return letter.to_uppercase().collect()).unwrap_or_default();
    return format!("{first}{}.", letters.as_str());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::Opening;

    #[test]
    fn an_area_says_what_it_is_and_until_when()
    {
        let mut area = ClosedArea {
            name: "The mainland".to_string(),
            danger: Danger::Barred,
            stars: 4,
            until: Some(Opening { category: "missions".to_string(), item: "bridge".to_string(), name: "The Bridge".to_string() }),
            note: None,
            outlines: Vec::new(),
            barriers: Vec::new(),
        };
        assert_eq!(label_of(&area), "The mainland is closed until “The Bridge”");
        area.danger = Danger::Police;
        assert_eq!(label_of(&area), "The mainland: police until “The Bridge”");
        area.until = None;
        assert_eq!(label_of(&area), "The mainland: always guarded");
        assert_eq!(sentence("4 wanted stars at once"), "4 wanted stars at once.");
        assert_eq!(sentence("roads barred"), "Roads barred.");
    }
}
