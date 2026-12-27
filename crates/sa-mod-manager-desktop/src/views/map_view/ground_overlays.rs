//! What a save says about the ground itself, laid over the map: which gang holds
//! which part of the city, and where the player has not been yet.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::sync::Arc;
use super::super::super::theme::{self, colors};
use super::super::super::window::{AreaPart, ShownMap, TurfShape, UnseenGround, gang_color};
use super::view_controls::{OVERLAY_MARGIN, PLATE_SIDE};
use crate::capabilities::world_map::{Gang, Territories};

/// How much of a gang's colour lies over its ground. The player's own stands out.
const RIVAL_TINT: f32 = 0.30;
const OWN_TINT: f32 = 0.46;
const RIVAL_EDGE: Stroke = Stroke { width: 1.0, color: Color32::from_black_alpha(120) };
const OWN_EDGE_WIDTH: f32 = 2.0;

/// The blue that San Andreas covers the unknown parts of its own map with.
pub(super) const UNSEEN: Color32 = Color32::from_rgb(38, 96, 176);
const UNSEEN_TINT: f32 = 0.55;
const UNSEEN_EDGE: f32 = 0.9;

const LEGEND_MARK: f32 = 9.0;
const LEGEND_GAP: f32 = 16.0;
const LEGEND_HEIGHT: f32 = 28.0;

fn on_screen(placed: Rect, part: &AreaPart) -> Rect
{
    return Rect::from_min_max(placed.lerp_inside(part.bounds.min.to_vec2()), placed.lerp_inside(part.bounds.max.to_vec2()));
}

/// Fill a part of an area, and give back its corners on the screen.
pub(super) fn tint_part(painter: &egui::Painter, part: &AreaPart, placed: Rect, color: Color32) -> Vec<Pos2>
{
    let points: Vec<Pos2> = part.corners.iter().map(|corner| return placed.lerp_inside(corner.to_vec2())).collect();
    let mut tint = egui::Mesh::default();
    for point in &points
    {
        tint.colored_vertex(*point, color);
    }
    for [one, two, three] in &part.triangles
    {
        tint.add_triangle(*one, *two, *three);
    }
    painter.add(tint);
    return points;
}

pub(super) fn draw_turf(painter: &egui::Painter, shapes: &[TurfShape], placed: Rect)
{
    let screen = painter.clip_rect();
    for shape in shapes
    {
        let Some(color) = shape.color else
        {
            continue;
        };
        for part in shape.parts.iter().filter(|part| return on_screen(placed, part).intersects(screen))
        {
            let tint = if shape.is_yours { OWN_TINT } else { RIVAL_TINT };
            let corners = tint_part(painter, part, placed, color.gamma_multiply(tint));
            let edge = if shape.is_yours { Stroke::new(OWN_EDGE_WIDTH, theme::mixed(color, Color32::WHITE, 0.35)) } else { RIVAL_EDGE };
            painter.add(egui::Shape::closed_line(corners, edge));
        }
    }
}

/// Whether any ground that a gang holds is seen on the canvas.
pub(super) fn is_turf_in_view(shapes: &[TurfShape], placed: Rect, canvas: Rect) -> bool
{
    let held = shapes.iter().filter(|shape| return shape.color.is_some());
    return held.flat_map(|shape| return &shape.parts).any(|part| return on_screen(placed, part).intersects(canvas));
}

/// Cover what the player has not been to, without a line between two such squares.
pub(super) fn draw_unseen(painter: &egui::Painter, ground: &UnseenGround, placed: Rect)
{
    let mut cover = egui::Mesh::default();
    let color = UNSEEN.gamma_multiply(UNSEEN_TINT);
    for square in &ground.squares
    {
        let Ok(first) = u32::try_from(cover.vertices.len()) else
        {
            break;
        };
        for corner in square
        {
            cover.colored_vertex(placed.lerp_inside(corner.to_vec2()), color);
        }
        let [one, two, three] = [1, 2, 3].map(|step| return first.saturating_add(step));
        cover.add_triangle(first, one, two);
        cover.add_triangle(first, two, three);
    }
    painter.add(cover);
    let edge = Stroke::new(1.5_f32, theme::mixed(UNSEEN, Color32::WHITE, 0.45).gamma_multiply(UNSEEN_EDGE));
    for side in &ground.borders
    {
        painter.line_segment(side.map(|corner| return placed.lerp_inside(corner.to_vec2())), edge);
    }
}

/// How many territories each gang has, on a plate at the foot of the map.
pub(super) struct TurfLegend<'m>
{
    pub(super) plate: Rect,
    /// Each gang with its number; the last words may be about none.
    words: Vec<(Option<&'m Gang>, Arc<egui::Galley>)>,
}

/// Lay the legend out, standing on `floor`. A narrow map has no room for it;
/// the list of what is drawn has the same.
pub(super) fn turf_legend<'m>(ui: &egui::Ui, painter: &egui::Painter, territories: &'m Territories, canvas: Rect, floor: f32) -> Option<TurfLegend<'m>>
{
    let style = ui.style();
    let words: Vec<_> = territories
        .counts()
        .into_iter()
        .map(|(gang, count)| {
            let font = if gang.is_yours { theme::strong_font(style, theme::SMALL_SIZE) } else { FontId::proportional(theme::SMALL_SIZE) };
            return (Some(gang), painter.layout_no_wrap(format!("{} {count}", gang.name), font, colors(ui).text));
        })
        .chain(territories.not_counted.iter().map(|_| {
            let font = FontId::proportional(theme::SMALL_SIZE);
            return (None, painter.layout_no_wrap("none counts yet".to_string(), font, colors(ui).muted));
        }))
        .collect();
    let width: f32 = words.iter().map(|(gang, letters)| return gang.map_or(0.0, |_| return LEGEND_MARK + 6.0) + letters.size().x + LEGEND_GAP).sum::<f32>() + LEGEND_GAP * 0.5;
    let room = canvas.width() - 2.0 * (PLATE_SIDE + 2.0 * OVERLAY_MARGIN);
    if width > room
    {
        return None;
    }
    let middle = pos2(canvas.center().x, floor - OVERLAY_MARGIN - LEGEND_HEIGHT / 2.0);
    return Some(TurfLegend { plate: Rect::from_center_size(middle, vec2(width, LEGEND_HEIGHT)), words });
}

pub(super) fn draw_turf_legend(ui: &egui::Ui, painter: &egui::Painter, legend: TurfLegend<'_>)
{
    let TurfLegend { plate, words } = legend;
    let middle = plate.center();
    painter.rect(plate, CornerRadius::same(theme::CARD_CORNER), colors(ui).surface, Stroke::new(1.0_f32, colors(ui).line), egui::StrokeKind::Inside);
    let mut left = plate.left() + LEGEND_GAP * 0.75;
    for (gang, letters) in words
    {
        if let Some(gang) = gang
        {
            let mark = Rect::from_min_size(pos2(left, middle.y - LEGEND_MARK / 2.0), vec2(LEGEND_MARK, LEGEND_MARK));
            painter.rect_filled(mark, CornerRadius::same(2), gang_color(gang.color));
            left = mark.right() + 6.0;
        }
        let wide = letters.size();
        painter.galley(pos2(left, middle.y - wide.y / 2.0), letters, colors(ui).text);
        left += wide.x + LEGEND_GAP;
    }
}

/// Who has the ground at a place: `East Beach: held by Los Santos Vagos`.
pub(super) fn turf_note(map: &ShownMap, place: [f64; 2]) -> Option<String>
{
    let territories = map.model.territories.as_ref()?;
    let territory = territories.at(place)?;
    return Some(match territories.holder_of(territory)
    {
        Some(gang) if gang.is_yours => format!("{}: yours", territory.name),
        Some(gang) => format!("{}: held by {}", territory.name, gang.name),
        None => format!("{}: nobody holds it", territory.name),
    });
}
