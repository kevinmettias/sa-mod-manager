//! What a save says about the ground itself, laid over the map: which gang holds
//! which part of the city, and where the player has not been yet.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Stroke, pos2, vec2};
use std::sync::Arc;
use super::super::super::theme::{self, colors};
use super::super::super::window::{AreaPart, ShownMap, TurfShape, UnseenGround, turf_color};
use super::view_controls::{OVERLAY_MARGIN, PLATE_SIDE};
use crate::capabilities::world_map::Territories;

/// How much of a gang's colour lies over its ground. The player's own stands out.
const RIVAL_TINT: f32 = 0.30;
const OWN_TINT: f32 = 0.46;
const RIVAL_EDGE: Stroke = Stroke { width: 1.0, color: Color32::from_black_alpha(120) };
const OWN_EDGE_WIDTH: f32 = 2.0;
/// The same while no territory can change hands: a thin veil, the same for all,
/// that leaves the map as it is.
const MUTED_TINT: f32 = 0.24;
const MUTED_EDGE: Stroke = Stroke { width: 1.0, color: Color32::from_black_alpha(70) };

/// How large a part of the canvas one territory is across, about, where its
/// colour begins to make room for the streets, and where it has made all of it.
const FROM_AFAR: f32 = 0.10;
const UP_CLOSE: f32 = 0.32;
/// What is left there of the colour over the ground. A band along the inside of
/// the edge says instead whose it is.
const LEFT_UP_CLOSE: f32 = 0.35;
const BAND_WIDTH: f32 = 7.0;
const BAND_TINT: f32 = 0.75;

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

/// How close the map is seen, by what a territory takes of it: 0 from afar, 1 where
/// a few of them fill the canvas.
fn closeness(shapes: &[TurfShape], placed: Rect, canvas: Rect) -> f32
{
    let (mut across, mut count) = (0.0_f32, 0.0_f32);
    for part in shapes.iter().flat_map(|shape| return &shape.parts)
    {
        across += on_screen(placed, part).area().max(0.0).sqrt();
        count += 1.0;
    }
    let share = across / count.max(1.0) / canvas.size().min_elem().max(1.0);
    return egui::remap_clamp(share, FROM_AFAR..=UP_CLOSE, 0.0..=1.0);
}

/// The corners in the order in which a line can be drawn on their inside.
fn clockwise(mut corners: Vec<Pos2>) -> Vec<Pos2>
{
    let next = corners.iter().cycle().skip(1);
    let twice_surface: f32 = corners.iter().zip(next).map(|(one, two)| return one.x * two.y - two.x * one.y).sum();
    if twice_surface < 0.0
    {
        corners.reverse();
    }
    return corners;
}

pub(super) fn draw_turf(painter: &egui::Painter, shapes: &[TurfShape], placed: Rect)
{
    let screen = painter.clip_rect();
    let near = closeness(shapes, placed, screen);
    for shape in shapes
    {
        let Some(color) = shape.color else
        {
            continue;
        };
        for part in shape.parts.iter().filter(|part| return on_screen(placed, part).intersects(screen))
        {
            let tint = match (shape.is_muted, shape.is_yours)
            {
                (true, _) => MUTED_TINT,
                (false, true) => OWN_TINT,
                (false, false) => RIVAL_TINT,
            };
            let tint = tint * egui::lerp(1.0..=LEFT_UP_CLOSE, near);
            let corners = clockwise(tint_part(painter, part, placed, color.gamma_multiply(tint)));
            if near > 0.0
            {
                let strength = if shape.is_muted { BAND_TINT * 0.6 } else { BAND_TINT };
                let band = egui::epaint::PathStroke::new(BAND_WIDTH * near, color.gamma_multiply(strength)).inside();
                painter.add(egui::Shape::closed_line(corners.clone(), band));
            }
            let edge = match (shape.is_muted, shape.is_yours)
            {
                (true, _) => MUTED_EDGE,
                (false, true) => Stroke::new(OWN_EDGE_WIDTH, theme::mixed(color, Color32::WHITE, 0.35)),
                (false, false) => RIVAL_EDGE,
            };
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
    for part in &ground.parts
    {
        painter.add(egui::Shape::closed_line(tint_part(painter, part, placed, color), edge));
    }
    for side in &ground.borders
    {
        painter.line_segment(side.map(|corner| return placed.lerp_inside(corner.to_vec2())), edge);
    }
}

/// How many territories each gang has, on a plate at the foot of the map.
pub(super) struct TurfLegend
{
    pub(super) plate: Rect,
    /// Each gang's colour with its name and number; the last words may be about none.
    words: Vec<(Option<Color32>, Arc<egui::Galley>)>,
}

/// Lay the legend out, standing on `floor`. A narrow map has no room for it;
/// the list of what is drawn has the same.
pub(super) fn turf_legend(ui: &egui::Ui, painter: &egui::Painter, territories: &Territories, canvas: Rect, floor: f32) -> Option<TurfLegend>
{
    let style = ui.style();
    let words: Vec<_> = territories
        .counts()
        .into_iter()
        .map(|(gang, count)| {
            let is_open = territories.not_counted.is_none();
            let font = if gang.is_yours && is_open { theme::strong_font(style, theme::SMALL_SIZE) } else { FontId::proportional(theme::SMALL_SIZE) };
            let ink = if is_open { colors(ui).text } else { colors(ui).muted };
            return (Some(turf_color(territories, gang)), painter.layout_no_wrap(format!("{} {count}", gang.name), font, ink));
        })
        .chain(territories.not_counted.iter().map(|_| {
            let font = FontId::proportional(theme::SMALL_SIZE);
            return (None, painter.layout_no_wrap("cannot be won yet".to_string(), font, colors(ui).text));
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

pub(super) fn draw_turf_legend(ui: &egui::Ui, painter: &egui::Painter, legend: TurfLegend)
{
    let TurfLegend { plate, words } = legend;
    let middle = plate.center();
    painter.rect(plate, CornerRadius::same(theme::CARD_CORNER), colors(ui).surface, Stroke::new(1.0_f32, colors(ui).line), egui::StrokeKind::Inside);
    let mut left = plate.left() + LEGEND_GAP * 0.75;
    for (gang, letters) in words
    {
        if let Some(color) = gang
        {
            let mark = Rect::from_min_size(pos2(left, middle.y - LEGEND_MARK / 2.0), vec2(LEGEND_MARK, LEGEND_MARK));
            painter.rect_filled(mark, CornerRadius::same(2), color);
            left = mark.right() + 6.0;
        }
        let wide = letters.size();
        painter.galley(pos2(left, middle.y - wide.y / 2.0), letters, colors(ui).text);
        left += wide.x + LEGEND_GAP;
    }
}

/// Who has the ground at a place, with the gang's colour: `Held by Los Santos Vagos`.
pub(super) fn turf_note(map: &ShownMap, place: [f64; 2]) -> Option<(Option<Color32>, String)>
{
    let territories = map.model.territories.as_ref()?;
    let territory = territories.at(place)?;
    return Some(match territories.holder_of(territory)
    {
        Some(gang) if gang.is_yours => (Some(turf_color(territories, gang)), format!("Yours: {}", gang.name)),
        Some(gang) => (Some(turf_color(territories, gang)), format!("Held by {}", gang.name)),
        None => (None, "No gang holds it".to_string()),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::Gang;

    const CANVAS: Rect = Rect { min: Pos2::ZERO, max: pos2(1000.0, 800.0) };

    fn square(side: f32) -> Vec<Pos2>
    {
        return vec![pos2(0.4, 0.4), pos2(0.4 + side, 0.4), pos2(0.4 + side, 0.4 + side), pos2(0.4, 0.4 + side)];
    }

    #[test]
    fn the_colour_makes_room_for_the_streets_up_close()
    {
        let corners = square(0.05);
        let bounds = Rect::from_points(&corners);
        let part = AreaPart { corners, triangles: Vec::new(), bounds, name_places: Vec::new() };
        let shapes = [TurfShape { color: Some(Color32::GREEN), is_yours: true, is_muted: false, parts: vec![part] }];
        let seen_at = |zoom: f32| return closeness(&shapes, Rect::from_center_size(CANVAS.center(), vec2(800.0, 800.0) * zoom), CANVAS);
        assert_eq!(seen_at(1.0), 0.0, "the whole map");
        assert!(seen_at(4.0) > 0.0 && seen_at(4.0) < 1.0, "{}", seen_at(4.0));
        assert_eq!(seen_at(16.0), 1.0, "a single territory");
        assert_eq!(closeness(&[], CANVAS, CANVAS), 0.0);
    }

    #[test]
    fn a_gang_is_shown_in_a_quiet_shade_while_no_territory_can_change_hands()
    {
        let gang = |color: [u8; 3]| return Gang { name: "One".to_string(), color, is_yours: false };
        let territories = |reason: Option<&str>| {
            return Territories {
                category: "territories".to_string(),
                gangs: vec![gang([200, 0, 200]), gang([70, 200, 0])],
                held: Vec::new(),
                not_counted: reason.map(str::to_string),
            };
        };
        let shown = |territories: &Territories| return territories.gangs.iter().map(|gang| return turf_color(territories, gang)).collect::<Vec<_>>();
        let (open, closed) = (shown(&territories(None)), shown(&territories(Some("the war has not begun"))));
        assert_eq!(open, [Color32::from_rgb(200, 0, 200), Color32::from_rgb(70, 200, 0)]);
        // What tells a colour from grey is the distance between its strongest and its weakest part.
        let strength = |color: &Color32| {
            let parts = [color.r(), color.g(), color.b()];
            return parts.iter().max().zip(parts.iter().min()).map(|(most, least)| return most.abs_diff(*least));
        };
        assert!(open.iter().zip(&closed).all(|(open, closed)| return strength(closed) < strength(open).map(|full| return full / 2)), "{closed:?}");
        assert_ne!(closed.first(), closed.last(), "the gangs can still be told apart");
    }

    #[test]
    fn a_band_lies_on_the_inside_whichever_way_the_corners_go_round()
    {
        let one_way = square(0.2);
        let other_way: Vec<Pos2> = one_way.iter().rev().copied().collect();
        assert_eq!(clockwise(one_way.clone()), one_way);
        assert_eq!(clockwise(other_way), one_way);
    }
}
