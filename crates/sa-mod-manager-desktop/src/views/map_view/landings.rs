//! Where something ends: the landing of a jump, the goal of a ride, with the way
//! there. From afar only that of the marker in question is drawn, close by those of
//! all that is still to do.

use eframe::egui::{self, Color32, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use super::super::super::window::{MapPanelState, ShownMap};
use super::super::hint::Said;
use super::super::hints;
use super::flight_canvas::Sight;
use super::markers::look_of;
use super::painted_sign::PaintedSign;
use crate::capabilities::search_words::SearchWords;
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

/// In the world in three dimensions the way of a jump rises over the straight line between
/// its ends by this share of how far it goes, and by at least and at most so many metres.
const RISE: f32 = 0.12;
const LEAST_RISE: f32 = 2.0;
const MOST_RISE: f32 = 16.0;
/// It goes over the highest thing under it by this many metres, so it lies over bridges and
/// rails and never through a house, whatever the camera shows of it.
const CLEARANCE: f32 = 1.5;
/// In how many steps the way of a jump is laid over the world.
const STEPS: u8 = 32;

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
        let search = panel.search.trim();
        let words = (!search.is_empty()).then(|| return SearchWords::new(search));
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
                let is_shown = is_long_enough && marker.state != MarkerState::Done && panel.shows_with(map, marker, words.as_ref());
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

    /// Draw them over the world in three dimensions: each way is a curve in the world itself,
    /// that rises between its ends and passes over what stands there, so it looks the same
    /// from every side of the camera.
    pub(super) fn draw_over_world(&self, painter: &egui::Painter, map: &ShownMap, pointed: Option<usize>, sight: &Sight<'_>)
    {
        for way in self.drawn(pointed)
        {
            let ink = look_of(map, &way.marker.category).color;
            let Some(ends) = way.marker.world.zip(way.marker.end) else
            {
                continue;
            };
            let [Some(start), Some(end)] = [ends.0, ends.1].map(|world| return map.place_of(world)) else
            {
                continue;
            };
            draw_way_over_world(painter, [start, end], way.to, if way.is_asked { ink } else { ink.gamma_multiply(UNASKED) }, sight);
        }
    }
}

/// The way of a jump through the world in three dimensions: from its start to its end, rising
/// over the straight line between them, and over the top of whatever stands under each step,
/// so that it passes over a bridge, a rail or a roof and not through it. Each step is a place
/// of the world in metres.
fn arc_over_world(sight: &Sight<'_>, [start, end]: [Pos2; 2]) -> Vec<[f32; 3]>
{
    let flown = sight.flown;
    let (from, to) = (flown.in_world(start), flown.in_world(end));
    let (from_high, to_high) = (flown.on_top(start)[2], flown.on_top(end)[2]);
    let far = (to[0] - from[0]).hypot(to[1] - from[1]);
    let rise = (far * RISE).clamp(LEAST_RISE, MOST_RISE);
    return (0..=STEPS)
        .map(|step| {
            let share = f32::from(step) / f32::from(STEPS);
            let place = [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
            let straight = from_high + (to_high - from_high) * share;
            let arch = straight + rise * 4.0 * share * (1.0 - share);
            let under = flown.on_top(flown.on_map(place))[2];
            return [place[0], place[1], arch.max(under + CLEARANCE)];
        })
        .collect();
}

/// The way of a jump over the world, with a ring around its landing.
fn draw_way_over_world(painter: &egui::Painter, [start, end]: [Pos2; 2], landing: Pos2, ink: Color32, sight: &Sight<'_>)
{
    let arc = arc_over_world(sight, [start, end]);
    let mut parts: Vec<Vec<Pos2>> = vec![Vec::new()];
    for step in &arc
    {
        match (sight.on_screen(*step), parts.last_mut())
        {
            (Some(point), Some(part)) => part.push(point),
            (None, Some(part)) if !part.is_empty() => parts.push(Vec::new()),
            _ => {}
        }
    }
    parts.retain(|part| return part.len() > 1);
    if let Some(head) = parts.last().and_then(|part| return part.last().zip(part.iter().rev().nth(1)))
    {
        let (tip, before) = (*head.0, *head.1);
        painter.add(arrow_head(tip, vec2(tip.x - before.x, tip.y - before.y).normalized(), ink));
    }
    for part in parts
    {
        painter.add(Shape::line(part.clone(), Stroke::new(4.5_f32, CASING)));
        painter.add(Shape::line(part, Stroke::new(2.0_f32, ink)));
    }
    painter.circle_stroke(landing, RING, Stroke::new(4.5_f32, CASING));
    painter.circle_stroke(landing, RING, Stroke::new(2.0_f32, ink));
    painter.circle_filled(landing, 2.0, ink);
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
    use super::super::super::super::window::{Flight, sample_map};
    use sa_mod_manager_world_flight::Camera;

    #[test]
    fn the_way_of_a_jump_in_the_world_rises_between_its_ends_and_over_what_stands_between()
    {
        let flight = Flight::over_a_plain(1000.0);
        let heights = flight.world().expect("it is there").heights();
        let corner = |x: f32, y: f32| return [x, y, 40.0];
        heights.cover([corner(450.0, 400.0), corner(550.0, 400.0), corner(550.0, 600.0)]);
        heights.cover([corner(450.0, 400.0), corner(550.0, 600.0), corner(450.0, 600.0)]);
        let camera = Camera::above([500.0, 500.0, 10.0], 1000.0);
        let sight = Sight::over(flight.world().expect("it is there"), camera, Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)));
        // From (200, 500) to (800, 500) on the map, 0 to 1 on both axes.
        let [start, end] = [pos2(0.2, 0.5), pos2(0.8, 0.5)];
        let arc = arc_over_world(&sight, [start, end]);
        assert_eq!(arc.len(), usize::from(STEPS) + 1);
        // The way goes over the slab of 40 m, and nowhere through it.
        let middle = arc.get(usize::from(STEPS) / 2).copied().expect("the middle step");
        assert!(middle[2] >= 40.0 + CLEARANCE - 0.01, "{middle:?}");
        // Over open ground it curves up in the middle and stays down at both ends.
        let open = [pos2(0.1, 0.8), pos2(0.4, 0.8)];
        let bow = arc_over_world(&sight, open);
        let (first, last) = (bow.first().copied().expect("a start"), bow.last().copied().expect("an end"));
        let top = bow.iter().map(|point| return point[2]).fold(f32::MIN, f32::max);
        assert!(top > first[2] + 1.0 && top > last[2] + 1.0, "{top} over {} and {}", first[2], last[2]);
        assert!((first[2] - (10.0 + CLEARANCE)).abs() < 0.01 && (last[2] - (10.0 + CLEARANCE)).abs() < 0.01);
        // Every step stays above the ground under it.
        for point in &bow
        {
            let ground = flight.world().expect("it is there").on_top(flight.world().expect("it is there").on_map([point[0], point[1]]))[2];
            assert!(point[2] >= ground + CLEARANCE - 0.01, "{point:?} above {ground}");
        }
    }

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
