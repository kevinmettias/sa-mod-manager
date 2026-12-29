//! The parts of the map where the player is hunted or cannot go yet: a tint that
//! says how long that lasts, the barriers on the roads, and a word on each.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use super::super::compact_text::as_sentence;
use super::super::hint::{Hint, Said};
use super::super::hints;
use super::super::icons::Icon;
use super::MapAction;
use super::canvas::picture_point;
use super::closed_line::closed_line;
use super::ground_overlays::{glow, on_canvas, tint_part};
use super::name_room::{Obstacles, covered_share};
use super::painted_sign::PaintedSign;
use super::super::super::theme::{self, colors};
use super::super::super::window::{AreaPart, ClosedShape, MapPanelState, ShownMap};
use crate::capabilities::world_map::{ClosedArea, Danger};
use std::sync::Arc;

const RED: Color32 = Color32::from_rgb(232, 66, 72);
const ORANGE: Color32 = Color32::from_rgb(242, 137, 48);
const YELLOW: Color32 = Color32::from_rgb(238, 203, 66);

/// How far the colour moves the ground from how it looks without it: little, as at the
/// start of a story most of the map is closed. The edge says it in full. On a dark map a
/// tenth of a bright colour is as much to the eye as a fifth of it on a light one.
const MOVED: f32 = 0.036;
const TINTS: std::ops::RangeInclusive<f32> = 0.05..=0.16;
/// So much of the colour is tried to see how far it moves a ground.
const TRIED: f32 = 0.1;
/// Who has come closer than the whole of a part wants to see its streets. From where it
/// is so many times as large as the canvas its colour makes room for them, and where it
/// is so many times, this much is left; a word over the map still says that it is closed.
const MAKES_ROOM: std::ops::RangeInclusive<f32> = 0.5..=1.2;
const LEFT_UP_CLOSE: f32 = 0.25;
const EDGE: f32 = 0.9;
/// The colour grows stronger towards the edge from so far inside, and from no more
/// than this share of a small part.
const GLOW: f32 = 0.55;
const GLOW_WIDTH: f32 = 12.0;
const MOST_OF_PART: f32 = 0.25;

/// A part narrower than this on the screen has no word on it.
const NARROWEST_NAMED: f32 = 190.0;

const LABEL_PLATE: Color32 = Color32::from_rgba_premultiplied(15, 18, 24, 225);
const LABEL_TEXT: Color32 = Color32::from_rgb(240, 243, 248);
/// Until when stands a step behind what is closed.
const LABEL_UNTIL: Color32 = Color32::from_rgb(190, 197, 208);

/// How far a word stays from the edge of the map.
const LABEL_ROOM: f32 = 6.0;

/// What a word under a mark weighs against one that is a whole area away from
/// where it stands best.
const COVERED_WEIGHT: f32 = 6.0;

/// The same for a word that reaches beyond its part, onto the sea or the next town.
const BEYOND_WEIGHT: f32 = 1.0;

/// The same for a word on two lines, which stands higher over the streets than one line.
const TWO_LINES_WEIGHT: f32 = 0.1;

/// The mark of a plate and the room around its words.
const MARK_ROOM: f32 = 28.0;
const PLATE_ROOM: [f32; 2] = [MARK_ROOM + 10.0, 10.0];
/// The plate of a sign without words.
const SIGN_ALONE: egui::Vec2 = vec2(32.0, 26.0);

/// Half the size of a barrier's mark, and how far beside it the pointer still means it.
const BARRIER: f32 = 5.5;
const BARRIER_REACH: f32 = 2.0;

/// Red is for good and orange until the story opens it; a star or two is no
/// reason to stay away, and yellow.
pub(super) fn closed_color(area: &ClosedArea) -> Color32
{
    return match (area.danger, area.is_for_good())
    {
        (Danger::Caution, _) => YELLOW,
        (Danger::Police | Danger::Barred, true) => RED,
        (Danger::Police | Danger::Barred, false) => ORANGE,
    };
}

/// Whether a route leads into these areas has something to say on this map.
pub(super) fn can_hold_up_a_route(map: &ShownMap) -> bool
{
    return map.can_place_markers() && map.model.closed.iter().any(|area| return area.danger >= Danger::Police);
}

/// Let routes into the closed areas, or keep them out again. The route that is there
/// keeps its stops, and those in closed areas come into it or leave it.
pub(super) fn turn_through_closed(panel: &mut MapPanelState) -> Option<MapAction>
{
    panel.through_closed = !panel.through_closed;
    return panel.route.as_ref().map(|route| return MapAction::TravelBy(route.travel(), route.order()));
}

/// What the colours of these areas mean, for the legend: the name of the hint is what
/// stands there.
pub(super) fn closed_legend(shapes: &[ClosedShape]) -> Vec<(Color32, &'static Hint)>
{
    let meanings: [(Color32, &'static Hint); 3] = [(ORANGE, &hints::map::CLOSED_FOR_NOW), (RED, &hints::map::ALWAYS_GUARDED), (YELLOW, &hints::map::TAKE_CARE)];
    let is_used = |color: Color32| return shapes.iter().any(|shape| return closed_color(&shape.area) == color);
    return meanings.into_iter().filter(|(color, _)| return is_used(*color)).collect();
}

pub(super) fn draw_closed_areas(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect)
{
    for shape in shapes
    {
        let color = closed_color(&shape.area);
        let tint = shape.ground.map_or(TRIED, |ground| return tint_over(ground, color));
        for part in seen_parts(painter, shape, placed)
        {
            draw_part(painter, part, placed, (color, tint));
        }
    }
}

fn seen_parts<'s>(painter: &egui::Painter, shape: &'s ClosedShape, placed: Rect) -> impl Iterator<Item = &'s AreaPart>
{
    let screen = painter.clip_rect();
    return shape.parts.iter().filter(move |part| return on_screen(placed, part.bounds).intersects(screen));
}

fn on_screen(placed: Rect, part: Rect) -> Rect
{
    return Rect::from_min_max(placed.lerp_inside(part.min.to_vec2()), placed.lerp_inside(part.max.to_vec2()));
}

/// How much of a colour moves a ground as far as any other one is moved.
fn tint_over(ground: Color32, color: Color32) -> f32
{
    let moved = theme::apart(ground, theme::mixed(ground, color, TRIED));
    return (TRIED * MOVED / moved.max(0.001)).clamp(*TINTS.start(), *TINTS.end());
}

fn draw_part(painter: &egui::Painter, part: &AreaPart, placed: Rect, (color, tint): (Color32, f32))
{
    tint_part(painter, part, placed, color.gamma_multiply(tint * left_of_tint(on_screen(placed, part.bounds), painter.clip_rect())));
    let line = on_canvas(&part.corners, placed);
    let width = GLOW_WIDTH.min(on_screen(placed, part.bounds).size().min_elem() * MOST_OF_PART);
    painter.add(glow(&line, true, width, color.gamma_multiply(GLOW)));
    painter.add(closed_line(&line, Stroke::new(1.5_f32, color.gamma_multiply(EDGE))));
}

/// How much of its colour a part keeps, by its size on the canvas.
fn left_of_tint(part: Rect, canvas: Rect) -> f32
{
    let times = part.area().max(0.0).sqrt() / canvas.size().min_elem().max(1.0);
    return egui::remap_clamp(times, MAKES_ROOM, 1.0..=LEFT_UP_CLOSE);
}

/// How far a word steps aside from marks that would cover it, in quarters of
/// its length and in three quarters of its height.
const SIDESTEPS: [f32; 5] = [0.0, -1.0, 1.0, -2.0, 2.0];

/// The word on a closed part, and the plate it stands on.
pub(super) struct ClosedLabel
{
    pub(super) plate: Rect,
    letters: Arc<egui::Galley>,
    color: Color32,
    area: Arc<ClosedArea>,
}

/// A word for every closed area with a part that is large enough, beside what the marks
/// cover where there is room. It stands on the largest part that is seen. Any other part
/// of the same area has the sign alone: to read the same words twice tells nothing new.
pub(super) fn closed_labels(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect, obstacles: &Obstacles) -> Vec<ClosedLabel>
{
    let mut labels: Vec<ClosedLabel> = Vec::new();
    for shape in shapes
    {
        let mut parts: Vec<&AreaPart> = seen_parts(painter, shape, placed).filter(|part| return on_screen(placed, part.bounds).width() >= NARROWEST_NAMED).collect();
        let seen_of = |part: &AreaPart| return on_screen(placed, part.bounds).intersect(painter.clip_rect()).area();
        parts.sort_by(|one, other| return seen_of(other).total_cmp(&seen_of(one)));
        let mut is_named = false;
        for part in parts
        {
            let taken: Vec<Rect> = labels.iter().map(|label| return label.plate).chain(obstacles.plates.iter().copied()).collect();
            let canvas = painter.clip_rect().shrink(LABEL_ROOM);
            let placed_in = |is_folded: bool| {
                let letters = if is_named { painter.layout_job(egui::text::LayoutJob::default()) } else { lettered(painter, &shape.area, is_folded) };
                let size = if is_named { SIGN_ALONE } else { vec2(letters.size().x + PLATE_ROOM[0], letters.size().y + PLATE_ROOM[1]) };
                let (weight, plate) = label_place(part, placed, canvas, size, &taken, &obstacles.marks)?;
                return Some((if is_folded { weight + TWO_LINES_WEIGHT } else { weight }, plate, letters));
            };
            // On an island narrower than the words they stand on two lines.
            let forms = [Some(false), shape.area.until.as_ref().filter(|_| return !is_named).map(|_| return true)];
            let best = forms.into_iter().flatten().filter_map(placed_in).min_by(|one, other| return one.0.total_cmp(&other.0));
            if let Some((_, plate, letters)) = best
            {
                labels.push(ClosedLabel { plate, letters, color: closed_color(&shape.area), area: Arc::clone(&shape.area) });
                is_named = true;
            }
        }
    }
    return labels;
}

/// The same over a world that is seen from the side, and only one for each area: its words
/// stand on the ground that is seen of it. `on_screen` says where a place of the map is.
pub(super) fn closed_labels_where(painter: &egui::Painter, shapes: &[ClosedShape], on_screen: impl Fn(Pos2) -> Option<Pos2>, obstacles: &Obstacles) -> Vec<ClosedLabel>
{
    let canvas = painter.clip_rect().shrink(LABEL_ROOM);
    let mut labels: Vec<ClosedLabel> = Vec::new();
    for shape in shapes
    {
        let places = shape.parts.iter().flat_map(|part| return &part.name_places);
        let places: Vec<Pos2> = places.filter_map(|place| return on_screen(*place)).filter(|point| return canvas.contains(*point)).collect();
        let ground = Rect::from_points(&places);
        if ground.width() < NARROWEST_NAMED
        {
            continue;
        }
        let taken: Vec<Rect> = labels.iter().map(|label| return label.plate).chain(obstacles.plates.iter().copied()).collect();
        let placed_in = |is_folded: bool| {
            let letters = lettered(painter, &shape.area, is_folded);
            let size = vec2(letters.size().x + PLATE_ROOM[0], letters.size().y + PLATE_ROOM[1]);
            let weigh = |point: &Pos2| {
                let plate = Rect::from_center_size(*point, size);
                let is_free = canvas.contains_rect(plate) && !taken.iter().any(|other| return other.intersects(plate));
                let away = point.distance(ground.center()) / ground.size().length().max(1.0);
                return is_free.then(|| return (covered_share(plate, &obstacles.marks) * COVERED_WEIGHT + away, plate));
            };
            let (weight, plate) = places.iter().filter_map(weigh).min_by(|(one, _), (other, _)| return one.total_cmp(other))?;
            return Some((if is_folded { weight + TWO_LINES_WEIGHT } else { weight }, plate, letters));
        };
        let forms = [Some(false), shape.area.until.as_ref().map(|_| return true)];
        if let Some((_, plate, letters)) = forms.into_iter().flatten().filter_map(placed_in).min_by(|one, other| return one.0.total_cmp(&other.0))
        {
            labels.push(ClosedLabel { plate, letters, color: closed_color(&shape.area), area: Arc::clone(&shape.area) });
        }
    }
    return labels;
}

/// The words on a plate: what is closed, and after it or below it until when.
fn lettered(painter: &egui::Painter, area: &ClosedArea, is_folded: bool) -> Arc<egui::Galley>
{
    let (what, until) = words_of(area);
    let style = painter.ctx().style();
    let mut words = egui::text::LayoutJob::default();
    words.append(&what, 0.0, egui::TextFormat::simple(theme::strong_font(&style, theme::SMALL_SIZE), LABEL_TEXT));
    if let Some(until) = until
    {
        let between = if is_folded { "\n" } else { " " };
        let font = egui::FontId::proportional(theme::SMALL_SIZE);
        words.append(&format!("{between}{until}"), 0.0, egui::TextFormat::simple(font, LABEL_UNTIL));
    }
    return painter.layout_job(words);
}

/// Where a plate of `size` stands best on a part, and what speaks against it: whole on
/// the screen, over no other one, under few marks, with both ends on the part, and near
/// to its middle.
fn label_place(part: &AreaPart, placed: Rect, canvas: Rect, size: egui::Vec2, taken: &[Rect], covered: &[Rect]) -> Option<(f32, Rect)>
{
    let middle = placed.lerp_inside(part.name_places.first()?.to_vec2());
    let across = on_screen(placed, part.bounds).size().length().max(1.0);
    let weigh = |plate: Rect| {
        if !canvas.contains_rect(plate) || taken.iter().any(|other| return other.intersects(plate))
        {
            return None;
        }
        return Some((covered_share(plate, covered) * COVERED_WEIGHT + plate.center().distance(middle) / across, plate));
    };
    let places = part.name_places.iter().map(|place| return Rect::from_center_size(placed.lerp_inside(place.to_vec2()), size));
    let best = lightest(part, placed, places.filter_map(weigh).collect())?;
    if covered_share(best.1, covered) <= 0.0
    {
        return Some(best);
    }
    let aside = SIDESTEPS.iter().flat_map(|down| return SIDESTEPS.iter().map(move |right| return vec2(right * size.x * 0.25, down * size.y * 0.75)));
    let moved = lightest(part, placed, aside.filter_map(|step| return weigh(best.1.translate(step))).collect());
    return Some(moved.filter(|(weight, _)| return *weight < best.0).unwrap_or(best));
}

/// The place that weighs least, once what reaches beyond the part weighs too. That takes
/// a look at the outline, so it is asked only of places that can still be the lightest.
fn lightest(part: &AreaPart, placed: Rect, mut places: Vec<(f32, Rect)>) -> Option<(f32, Rect)>
{
    places.sort_by(|one, other| return one.0.total_cmp(&other.0));
    let mut best: Option<(f32, Rect)> = None;
    for (weight, plate) in places
    {
        if best.is_some_and(|(least, _)| return weight >= least)
        {
            break;
        }
        let whole = weight + beyond(part, placed, plate) * BEYOND_WEIGHT;
        if best.is_none_or(|(least, _)| return whole < least)
        {
            best = Some((whole, plate));
        }
    }
    return best;
}

/// How much of a plate lies beyond the part, by a few points along its upper and its
/// lower half.
fn beyond(part: &AreaPart, placed: Rect, plate: Rect) -> f32
{
    const ALONG: [f32; 4] = [0.0, 0.25, 0.75, 1.0];
    const DOWN: [f32; 2] = [0.2, 0.8];
    let points = DOWN.iter().flat_map(|down| return ALONG.iter().map(move |along| return plate.lerp_inside(vec2(*along, *down))));
    let outside = points.filter(|point| return !part.holds_place(picture_point(placed, *point)));
    return outside.map(|_| return 0.125).sum();
}

/// The room the barriers' marks take.
pub(super) fn barrier_marks(shapes: &[ClosedShape], placed: Rect) -> impl Iterator<Item = Rect>
{
    let barriers = shapes.iter().flat_map(|shape| return &shape.barriers);
    return barriers.map(move |barrier| return Rect::from_center_size(placed.lerp_inside(barrier.to_vec2()), Vec2::splat(BARRIER * 2.0)));
}

/// The word or the barrier that the pointer is on, with what waits in its area.
pub(super) fn closed_sign_at(labels: &[ClosedLabel], shapes: &[ClosedShape], placed: Rect, pointer: Pos2) -> Option<PaintedSign>
{
    let barriers = shapes.iter().flat_map(|shape| return shape.barriers.iter().map(move |barrier| return (placed.lerp_inside(barrier.to_vec2()), &*shape.area)));
    return closed_sign_among(labels, barriers, pointer);
}

/// The same for barriers whose points on the screen are known, each with its area.
pub(super) fn closed_sign_among<'a>(labels: &[ClosedLabel], mut barriers: impl Iterator<Item = (Pos2, &'a ClosedArea)>, pointer: Pos2) -> Option<PaintedSign>
{
    if let Some(label) = labels.iter().find(|label| return label.plate.contains(pointer))
    {
        let said = Said::from(&hints::map::CLOSED_AREA).named(label_of(&label.area)).now(what_waits_in(&label.area));
        return Some(PaintedSign::new(label.plate, said));
    }
    let reach = Vec2::splat((BARRIER + BARRIER_REACH) * 2.0);
    let (mark, area) = barriers.map(|(point, area)| return (Rect::from_center_size(point, reach), area)).find(|(mark, _)| return mark.contains(pointer))?;
    return Some(PaintedSign::new(mark, Said::from(&hints::map::BARRED_ROAD).now(label_of(area))));
}

/// What happens to the player in an area, in whole sentences.
fn what_waits_in(area: &ClosedArea) -> String
{
    let effect = as_sentence(&area.effect_in_words());
    return area.note.as_ref().map_or_else(|| return effect.clone(), |note| return format!("{effect}\n{note}"));
}

/// The barriers. They lie over the names of the districts and under the markers.
pub(super) fn draw_barriers(painter: &egui::Painter, shapes: &[ClosedShape], placed: Rect)
{
    for shape in shapes
    {
        for barrier in &shape.barriers
        {
            draw_barrier(painter, placed.lerp_inside(barrier.to_vec2()), closed_color(&shape.area));
        }
    }
}

/// The words. They lie over the markers, which would cut them to pieces.
pub(super) fn draw_closed_labels(painter: &egui::Painter, labels: Vec<ClosedLabel>)
{
    for label in labels
    {
        draw_label(painter, label);
    }
}

/// What stands on the map: `San Fierro is closed until “The Green Sabre”`.
pub(super) fn label_of(area: &ClosedArea) -> String
{
    let (what, until) = words_of(area);
    return until.map_or_else(|| return what.clone(), |until| return format!("{what} {until}"));
}

/// The same as what is the matter with the area, and until when.
fn words_of(area: &ClosedArea) -> (String, Option<String>)
{
    let what = match area.danger
    {
        Danger::Barred => format!("{} is closed", area.name),
        // Somebody else than the police, whom the line below names.
        Danger::Caution if area.stars == 0 => format!("{}: beware", area.name),
        Danger::Police | Danger::Caution if area.until.is_some() => format!("{}: police", area.name),
        Danger::Police | Danger::Caution => return (format!("{}: always guarded", area.name), None),
    };
    return (what, Some(area.end_in_words()));
}

fn draw_label(painter: &egui::Painter, ClosedLabel { plate, letters, color, .. }: ClosedLabel)
{
    painter.rect(plate, CornerRadius::same(12), LABEL_PLATE, Stroke::new(1.2_f32, color), egui::StrokeKind::Inside);
    Icon::Warning.paint(painter, pos2(plate.left() + 16.0, plate.center().y), 14.0, color);
    painter.galley(pos2(plate.left() + MARK_ROOM, plate.center().y - letters.size().y / 2.0), letters, LABEL_TEXT);
}

/// The sign for no entry.
pub(super) fn draw_barrier(painter: &egui::Painter, point: Pos2, color: Color32)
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
    let color = closed_color(area);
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
    fn the_colour_makes_room_for_the_streets_up_close()
    {
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let left = |times: f32| return left_of_tint(Rect::from_center_size(canvas.center(), vec2(300.0 * times, 1200.0 * times)), canvas);
        assert!((left(0.45) - 1.0).abs() < 0.001, "all of it fits on the canvas");
        assert!(left(1.0) < left(0.7) && left(0.7) < 1.0);
        assert!((left(4.0) - LEFT_UP_CLOSE).abs() < 0.001);
    }

    #[test]
    fn a_dark_ground_gets_less_of_the_colour_and_is_moved_as_far()
    {
        let grounds = [Color32::from_rgb(40, 43, 44), Color32::from_rgb(84, 88, 90), Color32::from_rgb(190, 190, 176)];
        let [dark, between, light] = grounds.map(|ground| return tint_over(ground, ORANGE));
        assert!(dark < between && between < light, "{dark} {between} {light}");
        assert!(light <= *TINTS.end(), "the streets of a light map are seen as well");
        for (ground, tint) in grounds.into_iter().zip([dark, between])
        {
            let moved = theme::apart(ground, theme::mixed(ground, ORANGE, tint));
            assert!((moved - MOVED).abs() < MOVED * 0.25, "{ground:?} is moved by {moved}");
        }
    }

    #[test]
    fn on_an_island_narrower_than_the_words_they_stand_on_two_lines()
    {
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 600.0));
        let plate_on = |width: f32| {
            let corners = [pos2(0.0, 0.0), pos2(width, 0.0), pos2(width, 1.0), pos2(0.0, 1.0)].to_vec();
            let area = closed("The mainland", Some("A bridge too far away"));
            let shape = ClosedShape { area: area.into(), parts: vec![AreaPart::new(corners).expect("an outline")], barriers: Vec::new(), ground: None };
            let mut plate = None;
            let _ = egui::Context::default().run(egui::RawInput { screen_rect: Some(canvas), ..Default::default() }, |context| {
                let painter = context.layer_painter(egui::LayerId::background());
                plate = closed_labels(&painter, std::slice::from_ref(&shape), canvas, &Obstacles::default()).first().map(|label| return label.plate);
            });
            return plate.expect("a word");
        };
        let (wide, narrow) = (plate_on(1.0), plate_on(0.25));
        assert!(narrow.height() > wide.height() * 1.4 && narrow.width() < wide.width() * 0.8, "{wide:?} {narrow:?}");
        assert!(narrow.right() <= 250.0, "it stays on the island: {narrow:?}");
    }

    /// An area the story opens after `until`, or never.
    fn closed(name: &str, until: Option<&str>) -> ClosedArea
    {
        return ClosedArea {
            after: None,
            effect: None,
            name: name.to_string(),
            danger: Danger::Barred,
            stars: 4,
            until: until.map(|name| return Opening { category: "missions".to_string(), item: "bridge".to_string(), name: name.to_string() }),
            note: None,
            outlines: Vec::new(),
            barriers: Vec::new(),
        };
    }

    #[test]
    fn an_area_says_what_it_is_and_until_when()
    {
        let mut area = closed("The mainland", Some("The Bridge"));
        assert_eq!(label_of(&area), "The mainland is closed until “The Bridge”");
        assert_eq!(closed_color(&area), ORANGE, "the story opens it");
        area.danger = Danger::Police;
        assert_eq!(label_of(&area), "The mainland: police until “The Bridge”");
        area.until = None;
        assert_eq!(label_of(&area), "The mainland: always guarded");
        assert_eq!(closed_color(&area), RED, "nothing opens it");
        area.danger = Danger::Caution;
        assert_eq!(closed_color(&area), YELLOW, "a star or two");
        (area.stars, area.until) = (0, Some(Opening { category: "missions".to_string(), item: "peace".to_string(), name: "Peace".to_string() }));
        assert_eq!(label_of(&area), "The mainland: beware until “Peace”");
    }

    #[test]
    fn an_area_in_two_parts_has_its_words_once_on_the_larger_one()
    {
        let square = |from: [f32; 2], side: f32| {
            let [left, top] = from;
            return AreaPart::new(vec![pos2(left, top), pos2(left + side, top), pos2(left + side, top + side), pos2(left, top + side)]).expect("an outline");
        };
        let shape = ClosedShape { area: Arc::new(closed("The west", Some("The Bridge"))), parts: vec![square([0.0, 0.0], 0.3), square([0.4, 0.4], 0.6)], barriers: Vec::new(), ground: None };
        let context = egui::Context::default();
        let mut plates = Vec::new();
        let canvas = Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 1200.0));
        let _ = context.run(egui::RawInput { screen_rect: Some(canvas), ..Default::default() }, |context| {
            let painter = context.layer_painter(egui::LayerId::background());
            plates = closed_labels(&painter, std::slice::from_ref(&shape), canvas, &Obstacles::default()).into_iter().map(|label| return label.plate).collect();
        });
        let [words, sign] = plates.as_slice() else { panic!("one for each part: {plates:?}") };
        assert!(words.width() > 100.0 && words.center().x > 480.0, "{words:?}");
        assert!(sign.size() == SIGN_ALONE && sign.center().x < 360.0, "{sign:?}");
    }

    #[test]
    fn a_word_moves_out_from_under_the_marks_and_stays_on_the_screen()
    {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0));
        let bounds = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let name_places = [[0.5, 0.5], [0.5, 0.4], [0.2, 0.5], [0.99, 0.5]].map(|[x, y]| return pos2(x, y)).to_vec();
        let part = AreaPart { corners: Vec::new(), triangles: Vec::new(), bounds, name_places };
        let place = |taken: &[Rect], covered: &[Rect]| {
            return label_place(&part, screen, screen, vec2(200.0, 30.0), taken, covered).map(|(_, plate)| return plate.center().round());
        };
        assert_eq!(place(&[], &[]), Some(pos2(400.0, 300.0)));
        let mark = Rect::from_center_size(pos2(400.0, 300.0), vec2(50.0, 50.0));
        assert_eq!(place(&[], &[mark]), Some(pos2(400.0, 240.0)), "beside a mark");
        assert_eq!(place(&[Rect::from_center_size(pos2(400.0, 270.0), vec2(80.0, 80.0))], &[]), Some(pos2(160.0, 300.0)), "beside another word");
        assert_eq!(place(&[screen], &[]), None);

        let narrow = AreaPart { corners: Vec::new(), triangles: Vec::new(), bounds, name_places: vec![pos2(0.5, 0.5)] };
        let (_, aside) = label_place(&narrow, screen, screen, vec2(200.0, 30.0), &[], &[mark]).expect("a place");
        let tall = [pos2(0.4, 0.0), pos2(0.6, 0.0), pos2(0.6, 0.6), pos2(1.0, 0.6), pos2(1.0, 1.0), pos2(0.4, 1.0)].to_vec();
        let part = AreaPart::new(tall).expect("an outline");
        let (_, place) = label_place(&part, screen, screen, vec2(400.0, 30.0), &[], &[]).expect("a place");
        assert!(place.center().y > 360.0 && place.left() >= 320.0, "where the part is wide enough for the word: {place:?}");
        assert!(!aside.intersects(mark) && aside.center().distance(mark.center()) < 80.0, "a little aside where no other place is: {aside:?}");
    }
}
