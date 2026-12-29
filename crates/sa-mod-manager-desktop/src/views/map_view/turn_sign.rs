//! The sign with the next turn while the game runs: an arrow, how far it is until there, and
//! where the way leads. It is read from the corner of the eye, so it is large and says little.

use std::sync::Arc;

use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};

use super::lettering::{PLATE_EDGE, PLATE_TEXT};
use super::painted_sign::PaintedSign;
use super::route_line::{LINE_COLOR, length_in_words};
use super::super::compact_text::{fits_in, with_its_end};
use super::super::hint::Said;
use super::super::hints;
use super::super::super::theme;
use super::super::super::window::{LiveMark, MapRoute, NextTurn, ShownMap, next_turn};
use crate::capabilities::world_map::route::Travel;

/// What is free inside of the sign, and between the arrow and the words.
const EDGE: Vec2 = Vec2::new(12.0, 9.0);
const GAP: f32 = 12.0;
const ROW_GAP: f32 = 1.0;
/// Between the sign and something that lies in its place.
const BELOW: f32 = 8.0;
/// Half the size of the arrow, how thick it is, and half the width of its head.
const ARROW: f32 = 17.0;
const THICK: f32 = 5.5;
const HEAD: f32 = 8.5;
/// Hardly anything is seen through it: it has to be read at a glance on any ground.
const GROUND: Color32 = Color32::from_rgba_premultiplied(17, 21, 28, 243);
/// Closer than this, in metres, there is no time to read a figure.
const NOW: f64 = 25.0;
/// The name of the stop takes no more room than this.
const WIDEST: f32 = 230.0;
const QUIET: f32 = 0.74;

pub(super) struct TurnSign
{
    pub(super) plate: Rect,
    /// None where the way goes straight on to the stop.
    turn: Option<NextTurn>,
    far: Arc<egui::Galley>,
    stop: Option<Arc<egui::Galley>>,
}

/// The way to the next stop in metres, and where the player looks. Places of the world that a
/// map has at its left and right are there as well, whichever way a game counts.
fn way_ahead(map: &ShownMap, route: &MapRoute, live: LiveMark) -> Option<(Vec<[f64; 2]>, Option<[f64; 2]>)>
{
    let [wide, high] = map.sides_in_metres()?;
    let in_metres = |world: [f64; 2]| return map.place_of(world).map(|place| return [f64::from(place.x) * wide, f64::from(place.y) * high]);
    let line: Vec<[f64; 2]> = route.next_leg()?.line.iter().filter_map(|world| return in_metres(*world)).collect();
    let facing = live.forward.and_then(|[x, y]| {
        // A step long enough for the numbers of a map.
        let (from, to) = (in_metres(live.world)?, in_metres([live.world[0] + x * 50.0, live.world[1] + y * 50.0])?);
        return Some([to[0] - from[0], to[1] - from[1]]);
    });
    return Some((line, facing));
}

/// As a driver wants to hear it: in steps of ten metres, and later of a hundred.
fn rounded(metres: f64) -> f64
{
    let step = if metres < 1000.0 { 10.0 } else { 100.0 };
    return (metres / step).round() * step;
}

impl TurnSign
{
    /// The sign with the middle of its upper edge at `at`, or below what lies there already.
    /// `None` while no game runs, and where nothing is planned over roads.
    pub(super) fn of(painter: &egui::Painter, (map, route): (&ShownMap, Option<&MapRoute>), live: Option<LiveMark>, at: Pos2, taken: &[Rect]) -> Option<Self>
    {
        let sign = Self::of_turn(painter, (map, route?), live?)?;
        let (turn, route) = (sign.turn, route?);
        let name = route.next_stop()?.first_item().and_then(|key| return map.stop_marker(key)).map(|marker| return marker.item_name.as_str());
        let stop = name.map(|name| {
            let font = FontId::proportional(theme::SMALL_SIZE);
            // Behind a turn it is worth knowing how far it is altogether.
            let whole = route.next_leg().filter(|_| return turn.is_some()).and_then(|leg| return length_in_words(map, rounded(leg.length)));
            let left = whole.map_or_else(String::new, |left| return format!("  \u{b7}  {left}"));
            let name = painter.fonts(|fonts| return with_its_end(name, fits_in(fonts, &font, WIDEST)));
            return painter.layout_no_wrap(format!("{name}{left}"), font, PLATE_TEXT.gamma_multiply(QUIET));
        });
        let sign = Self { stop, ..sign };
        let mut plate = Align2::CENTER_TOP.anchor_size(at, sign.size());
        for _ in taken
        {
            let Some(other) = taken.iter().find(|other| return other.intersects(plate)) else
            {
                break;
            };
            plate = plate.translate(vec2(0.0, other.bottom() + BELOW - plate.top()));
        }
        return Some(Self { plate, ..sign });
    }

    /// The arrow and how far it is alone, for a small map that names the stop elsewhere.
    pub(super) fn small(painter: &egui::Painter, (map, route): (&ShownMap, Option<&MapRoute>), live: Option<LiveMark>, at: Pos2) -> Option<Self>
    {
        let sign = Self::of_turn(painter, (map, route?), live?)?;
        return Some(Self { plate: Align2::CENTER_TOP.anchor_size(at, sign.size()), ..sign });
    }

    fn of_turn(painter: &egui::Painter, (map, route): (&ShownMap, &MapRoute), live: LiveMark) -> Option<Self>
    {
        if live.is_inside || route.travel() == Travel::Air || !route.is_led()
        {
            return None;
        }
        let (line, facing) = way_ahead(map, route, live)?;
        let turn = next_turn(&line, facing);
        let whole = route.next_leg()?.length;
        let words = match turn
        {
            Some(turn) if turn.away <= 0.0 => "Turn around".to_string(),
            Some(turn) if turn.away < NOW => "Now".to_string(),
            Some(turn) => length_in_words(map, rounded(turn.away))?,
            None => length_in_words(map, rounded(whole))?,
        };
        let far = painter.layout_no_wrap(words, theme::strong_font(&painter.ctx().style(), 21.0), PLATE_TEXT);
        return Some(Self { plate: Rect::NOTHING, turn, far, stop: None });
    }

    fn size(&self) -> Vec2
    {
        let below = self.stop.as_ref().map_or(Vec2::ZERO, |stop| return vec2(stop.size().x, stop.size().y + ROW_GAP));
        let words = vec2(self.far.size().x.max(below.x), self.far.size().y + below.y);
        return vec2(words.x + 2.0 * (ARROW + EDGE.x) + GAP, words.y.max(2.0 * ARROW) + 2.0 * EDGE.y);
    }

    pub(super) fn sign_at(&self, pointer: Pos2) -> Option<PaintedSign>
    {
        return self.plate.contains(pointer).then(|| return PaintedSign::new(self.plate, Said::from(&hints::map::NEXT_TURN)));
    }

    pub(super) fn draw(self, painter: &egui::Painter)
    {
        let plate = self.plate;
        painter.rect(plate, 10.0, GROUND, Stroke::new(1.0_f32, PLATE_EDGE), egui::StrokeKind::Inside);
        let middle = pos2(plate.left() + EDGE.x + ARROW, plate.center().y);
        painter.extend(arrow(middle, self.turn.map_or(0.0, |turn| return turn.angle), LINE_COLOR));
        let left = middle.x + ARROW + GAP;
        let below = self.stop.as_ref().map_or(0.0, |stop| return stop.size().y + ROW_GAP);
        let top = plate.center().y - (self.far.size().y + below) / 2.0;
        let bottom = top + self.far.size().y;
        painter.galley(pos2(left, top), self.far, PLATE_TEXT);
        if let Some(stop) = self.stop
        {
            painter.galley(pos2(left, bottom + ROW_GAP), stop, PLATE_TEXT);
        }
    }
}

/// An arrow that comes from below and turns by so many degrees.
fn arrow(middle: Pos2, angle: f64, ink: Color32) -> Vec<Shape>
{
    // cast: allow an angle has few digits
    let angle = (angle as f32).to_radians();
    let at = |x: f32, y: f32| return pos2(middle.x + x * ARROW, middle.y + y * ARROW);
    let side = if angle < 0.0 { -1.0 } else { 1.0 };
    let (line, tip, way) = if angle.abs() > 2.6
    {
        // Back beside the way it came, with an arc over both.
        let arc = (0..=8_u8).map(|step| return (f32::from(step) * 22.5).to_radians()).map(|turn| return at(side * (-0.5 * turn.cos()), -0.3 - 0.5 * turn.sin()));
        let line: Vec<Pos2> = std::iter::once(at(-0.5 * side, 1.0)).chain(arc).chain([at(0.5 * side, 0.2)]).collect();
        (line, at(0.5 * side, 0.95), vec2(0.0, 1.0))
    }
    else
    {
        let way = vec2(angle.sin(), -angle.cos());
        // The whole of it stays in the middle of its place: the farther it turns, the higher up.
        let knee = [-way.x * 0.6, 0.2 - 0.5 * (1.0 - angle.cos())];
        let neck = at(knee[0] + way.x * 0.7, knee[1] + way.y * 0.7);
        (vec![at(knee[0], 1.0), at(knee[0], knee[1]), neck], at(knee[0] + way.x * 1.25, knee[1] + way.y * 1.25), way)
    };
    let across = way.rot90();
    let foot = pos2(tip.x - way.x * HEAD * 1.3, tip.y - way.y * HEAD * 1.3);
    let wing = |side: f32| return pos2(foot.x + across.x * HEAD * side, foot.y + across.y * HEAD * side);
    let joints: Vec<Shape> = line.iter().skip(1).map(|joint| return Shape::circle_filled(*joint, THICK / 2.0, ink)).collect();
    let mut shapes = vec![Shape::line(line, Stroke::new(THICK, ink))];
    shapes.extend(joints);
    shapes.push(Shape::convex_polygon(vec![tip, wing(1.0), wing(-1.0)], ink, Stroke::NONE));
    return shapes;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_length_is_told_in_round_steps()
    {
        let told: Vec<f64> = [4.0, 87.0, 996.0, 1240.0, 1260.0].map(rounded).to_vec();
        assert_eq!(told, [0.0, 90.0, 1000.0, 1200.0, 1300.0]);
    }

    #[test]
    fn the_arrow_points_the_way_that_the_road_turns()
    {
        let tip = |angle: f64| {
            let shapes = arrow(pos2(100.0, 100.0), angle, Color32::WHITE);
            let Some(Shape::Path(head)) = shapes.last() else
            {
                panic!("the head comes last");
            };
            return head.points.first().copied().expect("the tip");
        };
        assert!(tip(90.0).x > 105.0 && tip(-90.0).x < 95.0 && tip(0.0).y < 90.0);
        assert!(tip(180.0).y > 105.0 && tip(180.0).x > 100.0 && tip(-180.0).x < 100.0, "back again, on the side of the turn");
        for angle in [-180.0, -120.0, -45.0, 0.0, 60.0, 130.0, 180.0]
        {
            let room = arrow(pos2(0.0, 0.0), angle, Color32::WHITE).iter().fold(Rect::NOTHING, |room, shape| return room.union(shape.visual_bounding_rect()));
            assert!(room.size().max_elem() < 2.0 * ARROW + 12.0, "{angle}: {room:?}");
        }
    }
}
