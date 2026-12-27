//! The parts of the map where the player is hunted or cannot go yet: a tint in
//! the colour of how bad it is, the barriers on the roads, and a word on each.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, pos2, vec2};
use super::super::compact_text::as_sentence;
use super::super::icons::Icon;
use super::lettering::covered_share;
use super::super::super::theme::{self, colors};
use super::super::super::window::{ClosedPart, ClosedShape};
use crate::capabilities::world_map::{ClosedArea, Danger};
use std::sync::Arc;

const RED: Color32 = Color32::from_rgb(232, 66, 72);
const ORANGE: Color32 = Color32::from_rgb(242, 137, 48);
const YELLOW: Color32 = Color32::from_rgb(238, 203, 66);

/// How much of the colour lies over the map: little, as at the start of a story
/// most of the map is closed. The edge says it in full.
const TINT: f32 = 0.16;
const EDGE: f32 = 0.95;

/// A part narrower than this on the screen has no word on it.
const NARROWEST_NAMED: f32 = 190.0;

const LABEL_PLATE: Color32 = Color32::from_rgba_premultiplied(15, 18, 24, 225);
const LABEL_TEXT: Color32 = Color32::from_rgb(240, 243, 248);

/// How far a word stays from the edge of the map.
const LABEL_ROOM: f32 = 6.0;

/// What a word under a mark weighs against one that is a whole area away from
/// where it stands best.
const COVERED_WEIGHT: f32 = 6.0;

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
    painter.add(egui::Shape::closed_line(points, Stroke::new(2.0_f32, color.gamma_multiply(EDGE))));
}

/// The word on a closed part, and the plate it stands on.
pub(super) struct ClosedLabel
{
    pub(super) plate: Rect,
    letters: Arc<egui::Galley>,
    color: Color32,
}

/// A word for every closed part that is large enough, beside what the marks
/// cover where there is room.
pub(super) fn closed_labels(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect, covered: &[Rect]) -> Vec<ClosedLabel>
{
    let font = theme::strong_font(&painter.ctx().style(), theme::SMALL_SIZE);
    let mut labels: Vec<ClosedLabel> = Vec::new();
    for shape in shapes
    {
        for part in seen_parts(painter, shape, placed).filter(|part| return on_screen(placed, part.bounds).width() >= NARROWEST_NAMED)
        {
            let letters = painter.layout_no_wrap(label_of(&shape.area), font.clone(), LABEL_TEXT);
            let size = vec2(letters.size().x + 38.0, letters.size().y + 10.0);
            let taken: Vec<Rect> = labels.iter().map(|label| return label.plate).collect();
            if let Some(plate) = label_place(part, placed, painter.clip_rect().shrink(LABEL_ROOM), size, &taken, covered)
            {
                labels.push(ClosedLabel { plate, letters, color: danger_color(shape.area.danger) });
            }
        }
    }
    return labels;
}

/// Where a plate of `size` stands best on a part: whole on the screen, over no
/// other one, under few marks, and near to the middle of the part.
fn label_place(part: &ClosedPart, placed: Rect, canvas: Rect, size: egui::Vec2, taken: &[Rect], covered: &[Rect]) -> Option<Rect>
{
    let best = part.name_places.first()?;
    let across = on_screen(placed, part.bounds).size().length().max(1.0);
    let weighed = part.name_places.iter().filter_map(|place| {
        let plate = Rect::from_center_size(placed.lerp_inside(place.to_vec2()), size);
        if !canvas.contains_rect(plate) || taken.iter().any(|other| return other.intersects(plate))
        {
            return None;
        }
        let away = plate.center().distance(placed.lerp_inside(best.to_vec2())) / across;
        return Some((covered_share(plate, covered) * COVERED_WEIGHT + away, plate));
    });
    return weighed.min_by(|(one, _), (other, _)| return one.total_cmp(other)).map(|(_, plate)| return plate);
}

/// The barriers and the words. They lie over the names of the districts and
/// under the markers.
pub(super) fn draw_closed_labels(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect, labels: Vec<ClosedLabel>)
{
    for shape in shapes
    {
        for barrier in &shape.barriers
        {
            draw_barrier(painter, placed.lerp_inside(barrier.to_vec2()), danger_color(shape.area.danger));
        }
    }
    for label in labels
    {
        draw_label(painter, label);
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

fn draw_label(painter: &egui::Painter, ClosedLabel { plate, letters, color }: ClosedLabel)
{
    painter.rect(plate, CornerRadius::same(12), LABEL_PLATE, Stroke::new(1.2_f32, color), egui::StrokeKind::Inside);
    Icon::Warning.paint(painter, pos2(plate.left() + 16.0, plate.center().y), 14.0, color);
    painter.galley(pos2(plate.left() + 28.0, plate.center().y - letters.size().y / 2.0), letters, LABEL_TEXT);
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
                ui.add(egui::Label::new(theme::muted(ui, as_sentence(&area.effect_in_words()))).wrap());
                if let Some(note) = &area.note
                {
                    ui.add(egui::Label::new(theme::muted(ui, note)).wrap());
                }
            });
        });
    });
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
    }

    #[test]
    fn a_word_moves_out_from_under_the_marks_and_stays_on_the_screen()
    {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));
        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let name_places = [[0.5, 0.5], [0.5, 0.4], [0.2, 0.5], [0.99, 0.5]].map(|[x, y]| return pos2(x, y)).to_vec();
        let part = ClosedPart { corners: Vec::new(), triangles: Vec::new(), bounds, name_places };
        let place = |taken: &[Rect], covered: &[Rect]| {
            return label_place(&part, screen, screen, vec2(200.0, 30.0), taken, covered).map(|plate| return plate.center().round());
        };
        assert_eq!(place(&[], &[]), Some(pos2(400.0, 300.0)));
        let mark = Rect::from_center_size(pos2(400.0, 300.0), vec2(50.0, 50.0));
        assert_eq!(place(&[], &[mark]), Some(pos2(400.0, 240.0)), "beside a mark");
        assert_eq!(place(&[Rect::from_center_size(pos2(400.0, 270.0), vec2(80.0, 80.0))], &[]), Some(pos2(160.0, 300.0)), "beside another word");
        assert_eq!(place(&[screen], &[]), None);
    }
}
