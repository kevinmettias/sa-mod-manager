//! Where something ends: the landing of a jump, the goal of a ride, with the way
//! there. From afar only that of the marker in question is drawn, close by those of
//! all that is still to do.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::super::hint::Said;
use super::super::hints;
use super::markers::look_of;
use super::painted_sign::PaintedSign;
use crate::capabilities::world_map::{MapMarker, MarkerState};

/// A way shorter than this on the screen would lie under the mark it starts at.
const SHORTEST_WAY: f32 = 26.0;
/// A way longer than this goes across the map, and more of them than a few at once
/// hide it.
const LONGEST_OF_MANY: f32 = 220.0;
const FEW: usize = 3;
/// How strong a way is drawn that nobody asked for.
const UNASKED: f32 = 0.55;
const RING: f32 = 6.0;
/// How far beside its ring the pointer still means an end.
const REACH: f32 = 3.0;
const CASING: Color32 = Color32::from_black_alpha(150);

/// In how many pieces a way keeps names away, and how large each of them is.
const PIECES: u8 = 12;
const PIECE_SIDE: f32 = 7.0;

/// The ways to the ends of what the map shows.
pub(super) struct Landings<'m>
{
    ways: Vec<Way<'m>>,
    radius: f32,
}

impl<'m> Landings<'m>
{
    pub(super) fn lay_out(canvas: Rect, panel: &MapPanelState, map: &'m ShownMap, point_of: impl Fn(Pos2) -> Option<Pos2>, radius: f32) -> Self
    {
        let is_asked = |marker: &MapMarker| return [&panel.selected, &panel.pointed].into_iter().flatten().any(|key| return key.is(marker));
        let mut ways = Vec::new();
        for (index, marker) in map.model.markers.iter().enumerate()
        {
            let Some((start, end)) = marker.world.zip(marker.end) else
            {
                continue;
            };
            let [Some(start), Some(end)] = [start, end].map(|world| return map.place_of(world)) else
            {
                continue;
            };
            // A camera over the world may see only one of them.
            let [Some(from), Some(to)] = [start, end].map(&point_of) else
            {
                continue;
            };
            if canvas.intersects(Rect::from_two_pos(from, to))
            {
                let is_long_enough = from.distance(to) >= SHORTEST_WAY.max(radius * 2.5);
                let is_shown = is_long_enough && marker.state != MarkerState::Done && panel.shows(map, marker);
                ways.push(Way { index, marker, from, to, is_shown, is_asked: is_asked(marker) });
            }
        }
        return Self { ways, radius };
    }

    /// The ways to draw while the pointer is on the marker `pointed`.
    fn drawn(&self, pointed: Option<usize>) -> Vec<Way<'m>>
    {
        let ways = self.ways.iter().map(|way| return Way { is_asked: way.is_asked || pointed == Some(way.index), ..*way });
        return without_a_tangle(ways.filter(|way| return way.is_asked || way.is_shown).collect());
    }

    /// The ends, for names to stay clear of. The one that comes with the pointer is
    /// not among them: a name does not jump aside for it.
    pub(super) fn covered(&self) -> impl Iterator<Item = Rect>
    {
        return self.drawn(None).into_iter().map(|way| return Rect::from_center_size(way.to, Vec2::splat(RING * 2.0)));
    }

    /// The end that the pointer is on.
    pub(super) fn sign_at(&self, pointer: Pos2) -> Option<PaintedSign>
    {
        let way = self.drawn(None).into_iter().find(|way| return way.to.distance(pointer) <= RING + REACH)?;
        let said = Said::from(&hints::map::LANDING).named(format!("The end of {}", way.marker.item_name));
        return Some(PaintedSign::new(Rect::from_center_size(way.to, Vec2::splat(RING * 2.0)), said));
    }

    /// Where the ways there run, in small pieces: a name stands beside them where it can.
    pub(super) fn ways(&self) -> impl Iterator<Item = Rect>
    {
        let radius = self.radius;
        return self.drawn(None).into_iter().filter_map(move |way| return bow_of([way.from, way.to], radius)).flat_map(|[from, top, to]| {
            return (0..=PIECES).map(move |piece| {
                let share = f32::from(piece) / f32::from(PIECES);
                let point = from.lerp(top, share).lerp(top.lerp(to, share), share);
                return Rect::from_center_size(point, Vec2::splat(PIECE_SIDE));
            });
        });
    }

    /// Draw them, under the marks.
    pub(super) fn draw(&self, painter: &egui::Painter, map: &ShownMap, pointed: Option<usize>)
    {
        for way in self.drawn(pointed)
        {
            let ink = look_of(map, &way.marker.category).color;
            draw_way(painter, [way.from, way.to], if way.is_asked { ink } else { ink.gamma_multiply(UNASKED) }, self.radius);
        }
    }
}

#[derive(Clone, Copy)]
struct Way<'m>
{
    /// The place of the marker in the model's list.
    index: usize,
    marker: &'m MapMarker,
    from: Pos2,
    to: Pos2,
    /// Still to do, and long enough to be more than a blot at the mark.
    is_shown: bool,
    is_asked: bool,
}

impl Way<'_>
{
    fn is_across_the_map(&self) -> bool
    {
        return !self.is_asked && self.from.distance(self.to) > LONGEST_OF_MANY;
    }
}

/// The ways to draw: many long ones at once are left out, as they cross each other
/// and what lies under them.
fn without_a_tangle(mut ways: Vec<Way<'_>>) -> Vec<Way<'_>>
{
    if ways.iter().filter(|way| return way.is_across_the_map()).count() > FEW
    {
        ways.retain(|way| return !way.is_across_the_map());
    }
    return ways;
}

/// The way from the edge of a mark to the ring of its landing: its two ends, and between
/// them the point that it bends towards. There is none where they touch.
fn bow_of([start, end]: [Pos2; 2], radius: f32) -> Option<[Pos2; 3]>
{
    let way = start.distance(end);
    if way <= radius + RING
    {
        return None;
    }
    let (from, to) = (start.lerp(end, radius / way), end.lerp(start, RING / way));
    // It bends to the side, so the way there and one back are told apart.
    let bend = (from.distance(to) * 0.14).min(40.0) / way;
    let middle = from.lerp(to, 0.5);
    return Some([from, pos2(middle.x + (end.y - start.y) * bend, middle.y - (end.x - start.x) * bend), to]);
}

/// A bow from the edge of the mark to the landing, with a ring around that.
fn draw_way(painter: &egui::Painter, [start, end]: [Pos2; 2], ink: Color32, radius: f32)
{
    if let Some([from, top, to]) = bow_of([start, end], radius)
    {
        let bow = |stroke: Stroke| {
            return egui::epaint::QuadraticBezierShape::from_points_stroke([from, top, to], false, Color32::TRANSPARENT, stroke);
        };
        painter.add(bow(Stroke::new(4.5_f32, CASING)));
        painter.add(bow(Stroke::new(2.0_f32, ink)));
        painter.add(arrow_head(to, vec2(to.x - top.x, to.y - top.y).normalized(), ink));
    }
    painter.circle_stroke(end, RING, Stroke::new(4.5_f32, CASING));
    painter.circle_stroke(end, RING, Stroke::new(2.0_f32, ink));
    painter.circle_filled(end, 2.0, ink);
}

fn arrow_head(tip: Pos2, along: egui::Vec2, ink: Color32) -> Shape
{
    let wing = |side: f32| return pos2(tip.x - along.x * 9.0 - along.y * side, tip.y - along.y * 9.0 + along.x * side);
    return Shape::convex_polygon(vec![tip, wing(4.5), wing(-4.5)], ink, Stroke::new(1.0_f32, CASING));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn many_ways_across_the_map_are_left_out()
    {
        let map = sample_map();
        let marker = map.model.markers.first().expect("the sample has markers");
        let way = |length: f32, is_asked: bool| return Way { index: 0, marker, from: pos2(0.0, 0.0), to: pos2(length, 0.0), is_shown: true, is_asked };
        let left = |ways: Vec<Way<'_>>| return without_a_tangle(ways).iter().map(|way| return way.to.x).collect::<Vec<_>>();
        assert_eq!(left(vec![way(300.0, false), way(60.0, false)]), [300.0, 60.0], "a few long ones are no tangle");
        let mut many = vec![way(300.0, false); 5];
        many.extend([way(60.0, false), way(400.0, true)]);
        assert_eq!(left(many), [60.0, 400.0], "the short ones stay, and what was asked for");
    }

    #[test]
    fn an_end_is_kept_clear_of_names_and_one_of_what_is_done_only_shown_on_asking()
    {
        let mut map = sample_map();
        for marker in map.model.markers.iter_mut().take(2)
        {
            marker.end = marker.world.map(|[x, y]| return [x + 40.0, y]);
        }
        let picture = Rect::from_min_size(pos2(0.0, 0.0), vec2(2000.0, 2000.0));
        let landings = Landings::lay_out(picture, &MapPanelState::default(), &map, |place| return Some(picture.lerp_inside(place.to_vec2())), 10.0);
        let ends = |pointed: Option<usize>| return landings.drawn(pointed).iter().map(|way| return way.index).collect::<Vec<_>>();
        assert_eq!(ends(None), [1], "the first one is done");
        assert_eq!(ends(Some(0)), [0, 1]);
        assert_eq!(landings.covered().count(), 1);
        let end = landings.covered().next().expect("the end of the second one").center();
        assert!(landings.sign_at(end).is_some() && landings.sign_at(pos2(end.x + 40.0, end.y)).is_none());
    }
}
