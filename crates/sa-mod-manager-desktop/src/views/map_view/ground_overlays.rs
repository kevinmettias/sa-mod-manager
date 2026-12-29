//! What a save says about the ground itself, laid over the map: which gang holds
//! which part of the city, and where the player has not been yet.

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rangef, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;
use super::super::super::theme::{self, colors};
use super::super::super::window::{AreaPart, ShownMap, TurfShape, UnseenGround, turf_color};
use super::super::compact_text::as_sentence;
use super::super::hints;
use super::super::page_parts::counted;
use super::closed_line::closed_line;
use super::painted_sign::PaintedSign;
use super::view_controls::OVERLAY_MARGIN;
use crate::capabilities::world_map::Territories;

/// How much of a gang's colour lies over its ground. The player's own stands out.
const RIVAL_TINT: f32 = 0.30;
const OWN_TINT: f32 = 0.40;
/// The same while no territory can change hands: a thin veil, the same for all,
/// that leaves the map as it is.
const MUTED_TINT: f32 = 0.24;
/// Between two territories of one gang is only a hairline, in a light tone of its colour: a
/// dark one looks like a seam of the picture. Both of them draw it, so each draws half.
const BETWEEN_WIDTH: f32 = 1.0;
const BETWEEN_STRENGTH: f32 = 0.26;

/// How large a part of the canvas one territory is across, about, where its
/// colour begins to make room for the streets, and where it has made all of it.
const FROM_AFAR: f32 = 0.10;
const UP_CLOSE: f32 = 0.32;
/// What is left there of the colour over the ground. A glow along the inside of the
/// border says instead whose it is.
const LEFT_UP_CLOSE: f32 = 0.35;
/// How far it reaches from afar and up close, and never further than this share of a
/// territory.
const GLOW_WIDTHS: [f32; 2] = [3.0, 18.0];
const MOST_OF_GROUND: f32 = 0.3;
/// How strong it is, from the border inwards, by how much of its width is behind.
const GLOW: [(f32, f32); 4] = [(0.0, 0.62), (0.25, 0.34), (0.6, 0.1), (1.0, 0.0)];
/// A corner sharper than this many times the width gets a blunt glow.
const SHARPEST: f32 = 2.5;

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

/// How far the glow goes inwards at each place of a border, for a width of one: straight
/// from its sides, and at a corner to where the two sides of it meet.
fn inwards(line: &[Pos2], is_closed: bool) -> Vec<Vec2>
{
    let place = |index: usize| return line.get(index).copied().unwrap_or_default();
    // The ground lies on the right of each side.
    let across = |from: Pos2, to: Pos2| return vec2(from.y - to.y, to.x - from.x).normalized();
    let last = line.len().saturating_sub(1);
    let sides = (0..line.len()).map(|index| {
        let before = if index > 0 { Some(index.saturating_sub(1)) } else { is_closed.then_some(last) };
        let after = if index < last { Some(index.saturating_add(1)) } else { is_closed.then_some(0) };
        let before = before.map(|before| return across(place(before), place(index)));
        let after = after.map(|after| return across(place(index), place(after)));
        return match (before, after)
        {
            (Some(before), Some(after)) =>
            {
                let reach = 1.0 / (1.0 + before.dot(after)).max(1.0 / SHARPEST);
                vec2((before.x + after.x) * reach, (before.y + after.y) * reach)
            },
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => Vec2::ZERO,
        };
    });
    return sides.collect();
}

/// The colour of a gang along the inside of its border, less and less of it.
pub(super) fn glow(line: &[Pos2], is_closed: bool, width: f32, color: Color32) -> egui::Mesh
{
    let mut mesh = egui::Mesh::default();
    let inwards = inwards(line, is_closed);
    for (place, inward) in line.iter().zip(&inwards)
    {
        for (share, strength) in GLOW
        {
            let far = width * share;
            mesh.colored_vertex(pos2(place.x + inward.x * far, place.y + inward.y * far), color.gamma_multiply(strength));
        }
    }
    let (rows, count) = (u32::try_from(GLOW.len()).unwrap_or(0), u32::try_from(line.len()).unwrap_or(0));
    for index in 0..if is_closed { count } else { count.saturating_sub(1) }
    {
        let here = index.saturating_mul(rows);
        let next = index.saturating_add(1).checked_rem(count).unwrap_or(0).saturating_mul(rows);
        for row in 0..rows.saturating_sub(1)
        {
            let [one, two] = [here, next].map(|place| return place.saturating_add(row));
            let [below_one, below_two] = [one, two].map(|place| return place.saturating_add(1));
            mesh.add_triangle(one, two, below_one);
            mesh.add_triangle(below_one, two, below_two);
        }
    }
    return mesh;
}

/// The line of a border on the screen, without places that lie on each other: they
/// have no direction.
pub(super) fn on_canvas(line: &[Pos2], placed: Rect) -> Vec<Pos2>
{
    let mut places: Vec<Pos2> = Vec::with_capacity(line.len());
    for place in line.iter().map(|place| return placed.lerp_inside(place.to_vec2()))
    {
        if places.last().is_none_or(|last| return last.distance(place) > 0.1)
        {
            places.push(place);
        }
    }
    return places;
}

/// How strongly a gang's colour lies over its ground. Not at all once every part of the
/// city is the player's: the colour would tell nothing apart, and only cover the map.
pub(super) fn turf_tint(shape: &TurfShape, is_all_yours: bool) -> Option<f32>
{
    return match (shape.is_muted, shape.is_yours)
    {
        _ if is_all_yours => None,
        (true, _) => Some(MUTED_TINT),
        (false, true) => Some(OWN_TINT),
        (false, false) => Some(RIVAL_TINT),
    };
}

pub(super) fn draw_turf(painter: &egui::Painter, shapes: &[TurfShape], placed: Rect)
{
    let screen = painter.clip_rect();
    let near = closeness(shapes, placed, screen);
    let in_view = |shape: &&TurfShape| return shape.parts.iter().any(|part| return on_screen(placed, part).intersects(screen));
    let held: Vec<(&TurfShape, Color32)> = shapes.iter().filter(in_view).filter_map(|shape| return Some((shape, shape.color?))).collect();
    let is_all_yours = shapes.iter().all(|shape| return shape.is_yours);
    for (shape, color) in &held
    {
        let Some(tint) = turf_tint(shape, is_all_yours) else
        {
            continue;
        };
        let tint = tint * egui::lerp(1.0..=LEFT_UP_CLOSE, near);
        let between = Stroke::new(BETWEEN_WIDTH, theme::mixed(*color, Color32::WHITE, 0.35).gamma_multiply(BETWEEN_STRENGTH));
        for part in &shape.parts
        {
            let corners = tint_part(painter, part, placed, color.gamma_multiply(tint));
            painter.add(closed_line(&corners, between));
        }
    }
    // Over all of the ground, so that no neighbour covers half of a border.
    for (shape, color) in &held
    {
        let least_side = shape.parts.iter().map(|part| return on_screen(placed, part).size().min_elem()).fold(f32::INFINITY, f32::min);
        let width = egui::lerp(GLOW_WIDTHS[0]..=GLOW_WIDTHS[1], near).min(least_side * MOST_OF_GROUND);
        let strength = if shape.is_muted { 0.6 } else { 1.0 };
        let edge = match (shape.is_muted, shape.is_yours)
        {
            (true, _) => Stroke::new(1.0_f32, color.gamma_multiply(0.8)),
            (false, true) => Stroke::new(2.0_f32, theme::mixed(*color, Color32::WHITE, 0.35)),
            (false, false) => Stroke::new(1.5_f32, theme::mixed(*color, Color32::WHITE, 0.12)),
        };
        for border in &shape.borders
        {
            let line = on_canvas(&border.line, placed);
            painter.add(glow(&line, border.is_closed, width, color.gamma_multiply(strength)));
            painter.add(if border.is_closed { closed_line(&line, edge) } else { egui::Shape::line(line, edge) });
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
        painter.add(closed_line(&tint_part(painter, part, placed, color), edge));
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
    words: Vec<(LegendPart, Arc<egui::Galley>)>,
}

/// What a part of the legend is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LegendPart
{
    /// How many territories there are.
    All,
    /// A gang with its number of them, in its colour.
    Gang(Color32),
    /// That none can be won yet.
    Waits,
}

impl LegendPart
{
    /// The room of its colour before the words.
    fn mark_room(self) -> f32
    {
        return if matches!(self, Self::Gang(_)) { LEGEND_MARK + 6.0 } else { 0.0 };
    }
}

impl TurfLegend
{
    /// The gang that the pointer is on, or the words after all of them, which say that no
    /// territory can be won yet.
    pub(super) fn sign_at(&self, territories: &Territories, pointer: Pos2) -> Option<PaintedSign>
    {
        let mut left = self.plate.left() + LEGEND_GAP * 0.25;
        for (part, letters) in &self.words
        {
            let wide = part.mark_room() + letters.size().x + LEGEND_GAP;
            let room = Rect::from_x_y_ranges(left..=left + wide, self.plate.y_range());
            left += wide;
            if room.contains(pointer)
            {
                let why = territories.not_counted.as_deref().map(as_sentence).unwrap_or_default();
                let said = match part
                {
                    LegendPart::All => hints::map::TURF_ALL.named(letters.text().to_string()),
                    LegendPart::Gang(_) => hints::map::TURF_COUNT.named(letters.text().to_string()),
                    LegendPart::Waits => hints::map::TURF_WAITS.now(why),
                };
                return Some(PaintedSign::new(room, said));
            }
        }
        return None;
    }
}

/// Lay the legend out, standing on `floor`. A narrow map has no room for it;
/// the list of what is drawn has the same.
pub(super) fn turf_legend(
    ui: &egui::Ui,
    painter: &egui::Painter,
    territories: &Territories,
    floor: f32,
    seen_at: impl FnOnce(Rangef) -> Rangef,
) -> Option<TurfLegend>
{
    let style = ui.style();
    let small = || return FontId::proportional(theme::SMALL_SIZE);
    let gangs = territories
        .counts()
        .into_iter()
        .map(|(gang, count)| {
            let is_open = territories.not_counted.is_none();
            let font = if gang.is_yours && is_open { theme::strong_font(style, theme::SMALL_SIZE) } else { FontId::proportional(theme::SMALL_SIZE) };
            let ink = if is_open { colors(ui).text } else { colors(ui).muted };
            return (LegendPart::Gang(turf_color(territories, gang)), painter.layout_no_wrap(format!("{} {count}", gang.name), font, ink));
        })
        .chain(territories.not_counted.iter().map(|_| {
            return (LegendPart::Waits, painter.layout_no_wrap("cannot be won yet".to_string(), small(), colors(ui).text));
        }));
    let all = painter.layout_no_wrap(counted(territories.held.len(), "territory", "territories"), small(), colors(ui).muted);
    let mut words: Vec<(LegendPart, Arc<egui::Galley>)> = std::iter::once((LegendPart::All, all)).chain(gangs).collect();
    let width_of = |words: &[(LegendPart, Arc<egui::Galley>)]| {
        return words.iter().map(|(part, letters)| return part.mark_room() + letters.size().x + LEGEND_GAP).sum::<f32>() + LEGEND_GAP * 0.5;
    };
    let height = Rangef::new(floor - OVERLAY_MARGIN - LEGEND_HEIGHT, floor - OVERLAY_MARGIN);
    let seen = seen_at(height);
    if width_of(&words) > seen.span()
    {
        // Who has how many matters more than how many there are.
        words.remove(0);
    }
    let width = width_of(&words);
    if width > seen.span()
    {
        return None;
    }
    // It glides aside for a card and back.
    let across = ui.ctx().animate_value_with_time(ui.id().with("turf_legend_middle"), seen.center(), ui.style().animation_time);
    let middle = pos2(across, height.center());
    return Some(TurfLegend { plate: Rect::from_center_size(middle, vec2(width, LEGEND_HEIGHT)), words });
}

pub(super) fn draw_turf_legend(ui: &egui::Ui, painter: &egui::Painter, legend: TurfLegend)
{
    let TurfLegend { plate, words } = legend;
    let middle = plate.center();
    painter.rect(plate, CornerRadius::same(theme::CARD_CORNER), colors(ui).surface, Stroke::new(1.0_f32, colors(ui).line), egui::StrokeKind::Inside);
    let mut left = plate.left() + LEGEND_GAP * 0.75;
    for (part, letters) in words
    {
        if let LegendPart::Gang(color) = part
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
        let shapes = [TurfShape { item: "ground".to_string(), color: Some(Color32::GREEN), is_yours: true, is_muted: false, parts: vec![part], borders: Vec::new() }];
        let seen_at = |zoom: f32| return closeness(&shapes, Rect::from_center_size(CANVAS.center(), vec2(800.0, 800.0) * zoom), CANVAS);
        assert_eq!(seen_at(1.0), 0.0, "the whole map");
        assert!(seen_at(4.0) > 0.0 && seen_at(4.0) < 1.0, "{}", seen_at(4.0));
        assert_eq!(seen_at(16.0), 1.0, "a single territory");
        assert_eq!(closeness(&[], CANVAS, CANVAS), 0.0);
    }

    #[test]
    fn a_city_that_is_all_the_players_keeps_the_colours_of_its_map()
    {
        let shape = |is_yours: bool, is_muted: bool| {
            return TurfShape { item: "ground".to_string(), color: Some(Color32::GREEN), is_yours, is_muted, parts: Vec::new(), borders: Vec::new() };
        };
        assert_eq!(turf_tint(&shape(true, false), true), None);
        assert_eq!(turf_tint(&shape(true, false), false), Some(OWN_TINT), "somebody else still has a part");
        assert_eq!(turf_tint(&shape(false, false), false), Some(RIVAL_TINT));
        assert_eq!(turf_tint(&shape(false, true), false), Some(MUTED_TINT));
    }

    #[test]
    fn a_gang_is_shown_in_a_quiet_shade_while_no_territory_can_change_hands()
    {
        let gang = |color: [u8; 3]| return Gang { name: "One".to_string(), color, is_yours: false };
        let territories = |reason: Option<&str>| {
            return Territories {
                category: Some("territories".to_string()),
                gangs: vec![gang([200, 0, 200]), gang([70, 200, 0])],
                held: Vec::new(),
                not_counted: reason.map(str::to_string),
            };
        };
        let shown = |territories: &Territories| return territories.gangs.iter().map(|gang| return turf_color(territories, gang)).collect::<Vec<_>>();
        let (open, closed) = (shown(&territories(None)), shown(&territories(Some("the war has not begun"))));
        let is_green = |color: &Color32| return color.g() > color.r() && color.g() > color.b();
        assert_eq!(open.iter().map(is_green).collect::<Vec<_>>(), [false, true], "{open:?}");
        // What tells a colour from grey is the distance between its strongest and its weakest part.
        let strength = |color: &Color32| {
            let parts = [color.r(), color.g(), color.b()];
            return parts.iter().max().zip(parts.iter().min()).map(|(most, least)| return most.abs_diff(*least));
        };
        assert!(open.iter().zip(&closed).all(|(open, closed)| return strength(closed) < strength(open).map(|full| return full / 2)), "{closed:?}");
        assert_ne!(closed.first(), closed.last(), "the gangs can still be told apart");
    }

    #[test]
    fn the_glow_of_a_border_lies_inside_and_meets_at_the_corners()
    {
        let corners = vec![pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(100.0, 100.0), pos2(0.0, 100.0)];
        let near = |one: Vec2, other: Vec2| return (one - other).length() < 0.001;
        let around = inwards(&corners, true);
        let expected = [vec2(1.0, 1.0), vec2(-1.0, 1.0), vec2(-1.0, -1.0), vec2(1.0, -1.0)];
        assert!(around.iter().zip(expected).all(|(one, other)| return near(*one, other)), "{around:?}");
        let two_sides = inwards(corners.get(..3).unwrap_or_default(), false);
        let expected = [vec2(0.0, 1.0), vec2(-1.0, 1.0), vec2(-1.0, 0.0)];
        assert!(two_sides.iter().zip(expected).all(|(one, other)| return near(*one, other)), "{two_sides:?}");
        let mesh = glow(&corners, true, 10.0, Color32::GREEN);
        let inside = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        assert!(mesh.is_valid() && mesh.vertices.iter().all(|vertex| return inside.contains(vertex.pos)));
        // Four sides with three rows of two triangles.
        assert_eq!(mesh.indices.len(), 4 * 3 * 2 * 3);
    }
}
