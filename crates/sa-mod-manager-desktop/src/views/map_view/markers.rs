//! The markers on the map: one badge for each place, and one bubble for places
//! that would lie on top of each other.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use super::canvas::PLAYER_MARK;
use super::category_spotlight::Spotlight;
use super::lettering::covered_share;
use super::mark_motion::{Travel, beat};
use super::super::icons::arc;
use super::super::progress_marks::share_of;
use super::super::state_marks::{CategoryLook, Standing, category_color, ending_ring, state_color};
use super::super::super::theme;
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::world_map::tally::Tally;
use crate::capabilities::world_map::{MapMarker, MarkerState};

const SMALLEST_MARKER: f32 = 8.0;
/// The most that a marker takes with the whole map in sight.
const ROOMY_MARKER: f32 = 12.0;
/// How much of the way to the next place a marker takes, were they spread evenly.
const MARKER_SHARE: f32 = 0.125;
const LARGEST_MARKER: f32 = 14.0;
/// With every marker drawn by itself, those of the whole map have to be small.
const CROWDED_MARKER: f32 = 4.5;

/// How long markers take to a new size.
const RESIZE_SECONDS: f32 = 0.18;

/// How far beside a marker the pointer still finds it.
const MARKER_REACH: f32 = 4.0;

/// Places closer than this on the screen go into one bubble.
const GROUP_REACH: f32 = 34.0;
/// Two places beside each other can still be told apart.
const LEAST_GROUP: usize = 3;
/// From this zoom on, every place is drawn by itself.
const UNGROUPED_ZOOM: f32 = 7.0;

/// The bubble of the legend: so many colours, and how large it is beside the words.
const SAMPLE_CATEGORIES: usize = 5;
const SAMPLE_SIZE: f32 = 0.7;

const SMALLEST_BUBBLE: f32 = 14.0;
const LARGEST_BUBBLE: f32 = 25.0;
/// The room between two bubbles, and around the mark of the player.
const BUBBLE_GAP: f32 = 1.0;
const PLAYER_ROOM: f32 = 13.0;
/// A single place this close to the edge of a bubble is covered by it.
const COVERED: f32 = 3.0;
/// How far the colours of a bubble go towards its plate where all of it has to wait.
const WAITING: f32 = 0.5;
const BUBBLE_RING: f32 = 3.5;
/// The gap between two colours of a bubble's ring, in turns.
const RING_GAP: f32 = 0.012;

const PLATE: Color32 = Color32::from_rgb(20, 25, 33);
const PLATE_TEXT: Color32 = Color32::from_rgb(238, 242, 248);

/// One place with the items that are shown there.
#[derive(Clone, Debug)]
pub(super) struct Spot
{
    /// On the picture, 0 to 1 on both axes.
    pub(super) at: Pos2,
    /// The item that stands for the place, by its place in the model's list.
    pub(super) front: usize,
    pub(super) items: Vec<usize>,
    /// How many of them are missing, or may be.
    missing: usize,
    /// The user hid everything here, and it still shows through.
    is_faded: bool,
    /// Nothing is left to do here.
    is_done: bool,
}

impl Spot
{
    /// The item here whose category is brought out the furthest, and how far.
    fn brought_out<'m>(&self, spotlight: &Spotlight, map: &'m ShownMap) -> Option<(&'m MapMarker, f32)>
    {
        let mut furthest: Option<(&MapMarker, f32)> = None;
        let items = std::iter::once(&self.front).chain(&self.items);
        for marker in items.filter_map(|item| return map.model.markers.get(*item))
        {
            let out = spotlight.on(&marker.category);
            if out > furthest.map_or(0.0, |(_, most)| return most)
            {
                furthest = Some((marker, out));
            }
        }
        return furthest;
    }

    /// How many items of one category are missing here.
    fn missing_of(&self, category: &str, map: &ShownMap) -> usize
    {
        let markers = self.items.iter().filter_map(|item| return map.model.markers.get(*item));
        return markers.filter(|marker| return marker.category == category && marker.state == MarkerState::Missing).count();
    }
}

/// One place as it is drawn in this frame.
struct DrawnSpot<'m>
{
    spot: &'m Spot,
    /// The item that stands for the place now.
    marker: &'m MapMarker,
    point: Pos2,
    grown: f32,
    opacity: f32,
    /// How far its category is brought out.
    out: f32,
}

impl DrawnSpot<'_>
{
    /// Whether nothing is left here and nobody looks at it.
    fn lies_below_names(&self, hovered: Option<Hit>) -> bool
    {
        return self.spot.is_done && !self.spot.is_faded && self.out <= 0.0 && hovered != Some(Hit::Marker(self.spot.front));
    }

    /// What is drawn later lies above.
    fn layer(&self) -> u8
    {
        return match (self.spot.is_faded, self.out > HALF_OUT)
        {
            (true, _) => 0,
            (false, false) => urgency_of(self.marker).saturating_add(1),
            (false, true) => urgency_of(self.marker).saturating_add(BROUGHT_OUT),
        };
    }
}

/// Places that would cover each other, drawn as one.
#[derive(Clone, Debug)]
pub(super) struct Bubble
{
    pub(super) middle: Pos2,
    pub(super) spots: Vec<Spot>,
}

impl Bubble
{
    fn add(&mut self, spot: Spot)
    {
        // cast: allow a map has far fewer places than an f32 counts exactly
        let count = self.spots.len() as f32;
        self.middle = self.middle.lerp(spot.at, 1.0 / (count + 1.0));
        self.spots.push(spot);
    }

    /// Take in the places of another one.
    fn join(&mut self, other: Self)
    {
        // cast: allow a map has far fewer places than an f32 counts exactly
        let [own, others] = [self.spots.len() as f32, other.spots.len() as f32];
        self.middle = self.middle.lerp(other.middle, others / (own + others));
        self.spots.extend(other.spots);
    }

    /// The part of the picture its places are in.
    pub(super) fn part(&self) -> Rect
    {
        let mut part = Rect::from_min_max(self.middle, self.middle);
        for spot in &self.spots
        {
            part.extend_with(spot.at);
        }
        return part;
    }

    pub(super) fn items(&self) -> impl Iterator<Item = usize> + '_
    {
        return self.spots.iter().flat_map(|spot| return spot.items.iter().copied());
    }
}

/// How many items of one category a bubble holds.
pub(super) struct CategoryShare
{
    /// The category's place in the checklist.
    pub(super) index: usize,
    pub(super) id: String,
    pub(super) tally: Tally,
    /// How many of those left can be done now.
    pub(super) now: usize,
}

/// What a bubble holds, the category with the most left to do first.
pub(super) fn shares_of(map: &ShownMap, bubble: &Bubble) -> Vec<CategoryShare>
{
    let tallies = map.model.tallies(bubble.items().filter_map(|index| return map.model.markers.get(index)));
    let share = |(id, tally): (&str, Tally)| {
        let markers = bubble.items().filter_map(|index| return map.model.markers.get(index)).filter(|marker| return marker.category == id);
        let now = markers.filter(|marker| return marker.is_open() && marker.can_be_done_now()).count();
        return CategoryShare { index: map.category_index(id), id: id.to_string(), tally, now };
    };
    let mut shares: Vec<CategoryShare> = tallies.into_iter().map(share).collect();
    shares.sort_by_key(|share| return (std::cmp::Reverse(share.tally.left()), share.index));
    return shares;
}

/// Everything the filters let through, laid out for one frame.
pub(super) struct Marks
{
    pub(super) spots: Vec<Spot>,
    pub(super) bubbles: Vec<Bubble>,
    placed: Rect,
    radius: f32,
    /// The map is close enough for a name under each marker.
    is_named: bool,
    travel: Travel,
}

/// What of the marks is at one point of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit
{
    /// The marker at this place in the model's list.
    Marker(usize),
    /// The bubble at this place in [`Marks::bubbles`].
    Bubble(usize),
}

impl Marks
{
    /// `placed` is where the picture lies on the screen at `zoom`.
    pub(super) fn lay_out(panel: &MapPanelState, map: &ShownMap, placed: Rect, zoom: f32) -> Self
    {
        let spots = spots(panel, map);
        let is_grouped = !panel.ungrouped && !panel.calibrating && panel.route.is_none() && zoom < UNGROUPED_ZOOM;
        let least = if panel.ungrouped { CROWDED_MARKER } else { roomy_marker(vec2(placed.width() / zoom, placed.height() / zoom), spots.len()) };
        let radius = (least + zoom - 1.0).clamp(least, LARGEST_MARKER);
        let players: Vec<Pos2> = map.model.players.iter().filter_map(|player| return map.place_of(player.world)).collect();
        let (spots, bubbles) = if is_grouped { grouped(spots, steady_size(placed, zoom), &players) } else { (spots, Vec::new()) };
        return Self { spots, bubbles, placed, radius, is_named: zoom >= NAMED_ZOOM, travel: Travel::default() };
    }

    /// Let the marks come to their places from where they were drawn before.
    pub(super) fn moving(mut self, context: &egui::Context, map: &ShownMap) -> Self
    {
        let single = self.spots.iter().flat_map(|spot| return spot.items.iter().map(|item| return (*item, spot.at)));
        let together = self.bubbles.iter().flat_map(|bubble| return bubble.items().map(|item| return (item, bubble.middle)));
        let homes = single.chain(together).collect();
        let picture = map.picture.as_ref().map_or(0, |picture| return Arc::as_ptr(picture).addr());
        self.travel = Travel::follow(context, picture, homes);
        self.radius = context.animate_value_with_time(egui::Id::new("map_marker_radius"), self.radius, RESIZE_SECONDS);
        return self;
    }

    /// The parts of the screen that the marks take, for names to stay clear of. What
    /// is done lies below the names, see [`Self::draw_done`].
    pub(super) fn covered(&self, canvas: Rect) -> Vec<Rect>
    {
        let singles = self.spots.iter().filter(|spot| return !spot.is_faded && !spot.is_done).map(|spot| {
            let point = self.on_screen(spot.at);
            let mark = Rect::from_center_size(point, Vec2::splat(self.radius * 2.0));
            // The name of who gives a mission stands under its marker.
            return if self.is_named && spot.missing > 0 { mark.union(Rect::from_center_size(pos2(point.x, point.y + self.radius + 12.0), PERSON_ROOM)) } else { mark };
        });
        let bubbles = self.bubbles.iter().map(|bubble| {
            return Rect::from_center_size(self.on_screen(bubble.middle), Vec2::splat(bubble_radius(bubble) * 2.0));
        });
        return singles.chain(bubbles).filter(|mark| return mark.intersects(canvas)).collect();
    }

    /// Where a place is drawn now, and how far it has grown in.
    fn drawn(&self, spot: &Spot) -> (Pos2, f32)
    {
        let (at, grown) = self.travel.now(spot.items.first().copied().unwrap_or(spot.front), spot.at);
        return (self.on_screen(at), grown);
    }

    pub(super) fn radius(&self) -> f32
    {
        return self.radius;
    }

    fn on_screen(&self, at: Pos2) -> Pos2
    {
        return self.placed.lerp_inside(at.to_vec2());
    }

    /// How large the whole picture is on the screen.
    pub(super) fn size(&self) -> Vec2
    {
        return self.placed.size();
    }

    /// The items of a mark, in the order of the checklist. Single places that lie
    /// half under each other are one to the pointer. In a bubble what can be done
    /// now comes first.
    pub(super) fn items_at(&self, mark: Hit) -> Vec<usize>
    {
        match mark
        {
            Hit::Marker(front) =>
            {
                let Some(place) = self.spots.iter().find(|spot| return spot.front == front).map(|spot| return self.on_screen(spot.at)) else
                {
                    return Vec::new();
                };
                let here = self.spots.iter().filter(|spot| return self.on_screen(spot.at).distance(place) < self.radius);
                let mut items: Vec<usize> = here.flat_map(|spot| return spot.items.iter().copied()).collect();
                items.sort_unstable();
                return items;
            }
            Hit::Bubble(index) =>
            {
                let mut spots: Vec<&Spot> = self.bubbles.get(index).map_or_else(Vec::new, |bubble| return bubble.spots.iter().collect());
                spots.sort_by_key(|spot| return (std::cmp::Reverse(spot.missing.min(1)), spot.front));
                return spots.into_iter().flat_map(|spot| return spot.items.iter().copied()).collect();
            }
        }
    }

    /// One mark by itself at another place, as large as under the pointer.
    pub(super) fn draw_mark(&self, painter: &egui::Painter, map: &ShownMap, mark: Hit, point: Pos2)
    {
        match mark
        {
            Hit::Marker(front) =>
            {
                let Some(marker) = map.model.markers.get(front) else
                {
                    return;
                };
                let radius = self.radius + HOVER_GROWTH;
                draw_marker(painter, map, marker, point, radius);
                let items = self.items_at(mark).into_iter().filter_map(|item| return map.model.markers.get(item));
                let open = items.filter(|item| return item.is_open()).count();
                if open > 1
                {
                    draw_count(painter, pos2(point.x + radius * 0.8, point.y - radius * 0.8), open);
                }
            }
            Hit::Bubble(index) =>
            {
                if let Some(bubble) = self.bubbles.get(index)
                {
                    draw_bubble(painter, map, bubble, point, [1.0, 1.0]);
                }
            }
        }
    }

    /// Where a mark that was hit is on the screen.
    pub(super) fn room_of(&self, hit: Hit) -> Option<Rect>
    {
        let (at, radius) = match hit
        {
            Hit::Marker(front) => (self.spots.iter().find(|spot| return spot.front == front)?.at, self.radius),
            Hit::Bubble(index) => self.bubbles.get(index).map(|bubble| return (bubble.middle, bubble_radius(bubble)))?,
        };
        return Some(Rect::from_center_size(self.on_screen(at), Vec2::splat(radius * 2.0)));
    }

    /// What is under the pointer. Of two places it is the nearer one, and a
    /// place comes before a bubble.
    pub(super) fn at(&self, pointer: Pos2) -> Option<Hit>
    {
        let near = |at: Pos2, reach: f32| -> Option<f32> {
            let distance = self.on_screen(at).distance(pointer);
            return (distance <= reach).then_some(distance);
        };
        let spots = self.spots.iter().filter_map(|spot| return Some((near(spot.at, self.radius + MARKER_REACH)?, spot.front)));
        if let Some((_, front)) = spots.min_by(|(left, _), (right, _)| return left.total_cmp(right))
        {
            return Some(Hit::Marker(front));
        }
        let bubbles = self.bubbles.iter().enumerate();
        let bubbles = bubbles.filter_map(|(index, bubble)| return Some((near(bubble.middle, bubble_radius(bubble) + 2.0)?, index)));
        let nearest = bubbles.min_by(|(left, _), (right, _)| return left.total_cmp(right));
        return nearest.map(|(_, index)| return Hit::Bubble(index));
    }

    /// The places with nothing left, which the names on the map may cover. One that
    /// the pointer is on, or whose category is brought out, waits for [`Self::draw`].
    pub(super) fn draw_done(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, hovered: Option<Hit>)
    {
        let spotlight = self.spotlight(painter.ctx(), panel, map);
        self.draw_places(painter, panel, map, (&spotlight, hovered), true);
    }

    /// Bubbles lie below single places, done places below those with something
    /// left, and the selected marker on top of all.
    pub(super) fn draw(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, hovered: Option<Hit>)
    {
        let area = painter.clip_rect().expand(LARGEST_BUBBLE);
        let spotlight = self.spotlight(painter.ctx(), panel, map);
        let near = |mark: (&str, usize), is_hovered: bool| return painter.ctx().animate_bool(egui::Id::new(("map_mark", mark)), is_hovered);
        for (index, bubble) in self.bubbles.iter().enumerate()
        {
            let first = bubble.items().next().unwrap_or(0);
            let (at, grown) = self.travel.now(first, bubble.middle);
            let point = self.on_screen(at);
            if area.contains(point)
            {
                let near = near(("bubble", first), hovered == Some(Hit::Bubble(index)));
                draw_bubble(&at_opacity(painter, grown * spotlight.opacity(0.0)), map, bubble, point, [near, grown]);
            }
        }
        self.draw_places(painter, panel, map, (&spotlight, hovered), false);
        self.draw_people(painter, map, &spotlight);
        if let Some(marker) = panel.selected_marker(map)
            && let Some(at) = map.place(marker)
        {
            let (point, radius) = (self.on_screen(at), self.radius.max(SMALLEST_MARKER) + 2.0);
            if let Some(part) = beat(painter.ctx(), egui::Id::new("map_selected_beat"), (&marker.category, &marker.item_id))
            {
                let ring = Stroke::new(3.0 * (1.0 - part), Color32::WHITE.gamma_multiply(0.8 * (1.0 - part)));
                painter.circle_stroke(point, radius + 6.0 + part * 26.0, ring);
            }
            painter.circle_filled(point, radius + 7.0, Color32::from_black_alpha(90));
            painter.circle_stroke(point, radius + 6.0, Stroke::new(3.0_f32, Color32::WHITE));
            draw_marker(painter, map, marker, point, radius);
        }
    }

    /// The single places, either those that lie below the names or all others.
    fn draw_places(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, (spotlight, hovered): (&Spotlight, Option<Hit>), is_below: bool)
    {
        let area = painter.clip_rect().expand(LARGEST_BUBBLE);
        let near = |mark: (&str, usize), is_hovered: bool| return painter.ctx().animate_bool(egui::Id::new(("map_mark", mark)), is_hovered);
        let single = self.spots.iter().filter_map(|spot| return self.drawn_alone(spot, map, spotlight));
        let mut drawn: Vec<DrawnSpot<'_>> = single.chain(self.out_of_bubbles(map, spotlight)).collect();
        drawn.retain(|drawn| return area.contains(drawn.point) && drawn.lies_below_names(hovered) == is_below);
        drawn.sort_by_key(DrawnSpot::layer);
        for DrawnSpot { spot, marker, point, grown, opacity, out } in drawn
        {
            let near = near(("place", spot.front), hovered == Some(Hit::Marker(spot.front)));
            let painter = &at_opacity(painter, opacity);
            let radius = self.radius * grown + HOVER_GROWTH * near.max(out);
            if spot.is_faded
            {
                draw_marker(&at_opacity(painter, egui::lerp(FADED..=0.7, near)), map, marker, point, radius);
                continue;
            }
            draw_marker(&at_opacity(painter, grown), map, marker, point, radius);
            // What has to wait is dark, and is found by its ring when it is brought out.
            let ringed = if marker.state == MarkerState::Done { near } else { near.max(out) };
            if ringed > 0.0
            {
                painter.circle_stroke(point, radius + 3.0, Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(ringed)));
            }
            if panel.pins.note(&marker.category, &marker.item_id).is_some()
            {
                painter.circle(pos2(point.x - radius * 0.8, point.y - radius * 0.8), 3.0, PLATE_TEXT, Stroke::new(1.0_f32, PLATE));
            }
            let missing = if out > HALF_OUT { spot.missing_of(&marker.category, map) } else { spot.missing };
            if missing > 1
            {
                draw_count(painter, pos2(point.x + radius * 0.8, point.y - radius * 0.8), missing);
            }
        }
    }
}

/// From here on a category is the one to look at.
const HALF_OUT: f32 = 0.5;

/// Marks of the category that is brought out lie this many layers above the others.
const BROUGHT_OUT: u8 = 10;

/// How much of a marker that the user hid is left to be seen.
const FADED: f32 = 0.28;

/// How much a mark grows under the pointer, in points.
pub(super) const HOVER_GROWTH: f32 = 2.5;

/// About the room that the name of a person takes under a marker.
const PERSON_ROOM: Vec2 = vec2(64.0, 17.0);

/// How large a marker is with the whole map in sight: the fewer places there
/// are and the larger the window is, the more of the map each of them gets.
fn roomy_marker(whole: Vec2, places: usize) -> f32
{
    // cast: allow a count of places is far below what an f32 holds exactly
    let apart = (whole.x * whole.y / places.max(1) as f32).max(0.0).sqrt();
    return (apart * MARKER_SHARE).clamp(SMALLEST_MARKER, ROOMY_MARKER);
}

/// The same painter, through which everything is this visible.
fn at_opacity(painter: &egui::Painter, opacity: f32) -> egui::Painter
{
    let mut painter = painter.clone();
    painter.multiply_opacity(opacity);
    return painter;
}

/// From this zoom on, the missions say who gives them.
const NAMED_ZOOM: f32 = 1.9;

impl Marks
{
    /// Which of the categories that are drawn the pointer brings out.
    fn spotlight(&self, context: &egui::Context, panel: &MapPanelState, map: &ShownMap) -> Spotlight
    {
        let single = self.spots.iter().flat_map(|spot| return spot.items.iter().copied());
        let items = single.chain(self.bubbles.iter().flat_map(Bubble::items));
        let drawn: BTreeSet<&str> = items.filter_map(|item| return map.model.markers.get(item)).map(|marker| return marker.category.as_str()).collect();
        return Spotlight::follow(context, panel.pointed_category.as_deref(), drawn.into_iter());
    }

    /// A place that is in no bubble.
    fn drawn_alone<'m>(&'m self, spot: &'m Spot, map: &'m ShownMap, spotlight: &Spotlight) -> Option<DrawnSpot<'m>>
    {
        let (point, grown) = self.drawn(spot);
        let (marker, out) = match spot.brought_out(spotlight, map).filter(|(_, out)| return *out > HALF_OUT)
        {
            Some(brought_out) => brought_out,
            None =>
            {
                let marker = map.model.markers.get(spot.front)?;
                (marker, spotlight.on(&marker.category))
            }
        };
        return Some(DrawnSpot { spot, marker, point, grown, opacity: spotlight.opacity(out), out });
    }

    /// The places in bubbles that are brought out, on the way to where they are.
    fn out_of_bubbles<'m>(&'m self, map: &'m ShownMap, spotlight: &'m Spotlight) -> impl Iterator<Item = DrawnSpot<'m>>
    {
        return self.bubbles.iter().flat_map(move |bubble| {
            let from = self.on_screen(bubble.middle);
            return bubble.spots.iter().filter_map(move |spot| {
                let (marker, out) = spot.brought_out(spotlight, map)?;
                return Some(DrawnSpot { spot, marker, point: from.lerp(self.on_screen(spot.at), out), grown: 1.0, opacity: out, out });
            });
        });
    }

    /// Who gives what is left to do, at each marker that has the room.
    fn draw_people(&self, painter: &egui::Painter, map: &ShownMap, spotlight: &Spotlight)
    {
        if !self.is_named
        {
            return;
        }
        let square = |center: Pos2, half: f32| return Rect::from_center_size(center, Vec2::splat(half * 2.0));
        // No name is written under where the player saved, nor over another name.
        let saved = map.model.players.iter().filter_map(|player| return map.place_of(player.world));
        let mut taken: Vec<Rect> = saved.map(|at| return square(self.on_screen(at), PLAYER_MARK + 3.0)).collect();
        let marks: Vec<(usize, Rect)> = self
            .spots
            .iter()
            .filter(|spot| return !spot.is_faded)
            .map(|spot| return (spot.front, square(self.on_screen(spot.at), self.radius)))
            .collect();
        let font = theme::strong_font(&painter.ctx().style(), theme::TINY_SIZE + 0.5);
        let mut named: Vec<(&str, Pos2)> = Vec::new();
        for spot in self.spots.iter().filter(|spot| return !spot.is_faded)
        {
            let Some(marker) = map.model.markers.get(spot.front).filter(|marker| return marker.state != MarkerState::Done) else
            {
                continue;
            };
            let (point, _) = self.drawn(spot);
            let Some(person) = marker.person.as_ref().filter(|_| return painter.clip_rect().contains(point)) else
            {
                continue;
            };
            // Two places of one person beside each other are named once.
            if named.iter().any(|(name, at)| return *name == person && at.distance(point) < SAME_PERSON_ROOM)
            {
                continue;
            }
            let galley = painter.layout_no_wrap(person.clone(), font.clone(), PLATE_TEXT);
            let size = vec2(galley.size().x + 10.0, galley.size().y + 3.0);
            let is_free = |plate: &Rect| {
                let covered: Vec<Rect> = marks.iter().filter(|(front, _)| return *front != spot.front).map(|(_, mark)| return *mark).collect();
                return !taken.iter().any(|other| return other.intersects(*plate)) && covered_share(*plate, &covered) <= MOST_UNDER_MARKS;
            };
            let Some(plate) = name_places(point, self.radius, size).into_iter().find(is_free) else
            {
                continue;
            };
            let painter = at_opacity(painter, spotlight.opacity(spotlight.on(&marker.category)));
            painter.rect_filled(plate, 5.0, PLATE.gamma_multiply(0.88));
            painter.galley(pos2(plate.left() + 5.0, plate.top() + 1.5), galley, PLATE_TEXT);
            taken.push(plate);
            named.push((person, point));
        }
    }
}

/// So near to a marker with the same name, a marker needs none of its own.
const SAME_PERSON_ROOM: f32 = 60.0;

/// The part of a name that may lie over other markers.
const MOST_UNDER_MARKS: f32 = 0.12;

/// Where the name of a person can stand at a marker, the best place first:
/// below it, above, to the right and to the left.
pub(super) fn name_places(point: Pos2, radius: f32, size: Vec2) -> [Rect; 4]
{
    let below = radius + 4.0 + size.y / 2.0;
    // The count at the upper right of the marker stays free.
    let aside = radius + 10.0 + size.x / 2.0;
    let places = [vec2(0.0, below), vec2(0.0, -below - 3.0), vec2(aside, 0.0), vec2(-aside, 0.0)];
    return places.map(|place| return Rect::from_center_size(pos2(point.x + place.x, point.y + place.y), size));
}

/// How much a marker wants to be seen: what can be done now the most.
pub(super) fn urgency_of(marker: &MapMarker) -> u8
{
    return match Standing::of(marker)
    {
        Standing::Done => 0,
        Standing::Missed => 1,
        Standing::Later => 2,
        Standing::Unknown => 3,
        Standing::Open => 4,
    };
}

fn spots(panel: &MapPanelState, map: &ShownMap) -> Vec<Spot>
{
    let mut spots: Vec<Spot> = Vec::new();
    let mut places: HashMap<[u64; 2], usize> = HashMap::new();
    // The places with items that the save only counts.
    let mut counted: BTreeSet<usize> = BTreeSet::new();
    for (index, marker) in map.model.markers.iter().enumerate().filter(|(_, marker)| return panel.shows(map, marker))
    {
        let (Some(world), Some(at)) = (marker.world, map.place(marker)) else
        {
            continue;
        };
        let is_faded = panel.pins.hiding(marker).is_some();
        let is_done = marker.state == MarkerState::Done;
        let missing = usize::from(marker.state == MarkerState::Missing && !is_faded);
        let place = *places.entry(world.map(f64::to_bits)).or_insert(spots.len());
        if marker.is_perhaps_missing && !is_faded
        {
            counted.insert(place);
        }
        let Some(spot) = spots.get_mut(place) else
        {
            spots.push(Spot { at, front: index, items: vec![index], missing, is_faded, is_done });
            continue;
        };
        spot.missing = spot.missing.saturating_add(missing);
        if is_faded && !spot.is_faded
        {
            continue;
        }
        if spot.is_faded && !is_faded
        {
            // What is still to be seen here stands for the place.
            (spot.items, spot.front, spot.is_faded, spot.is_done) = (vec![index], index, false, is_done);
            continue;
        }
        spot.items.push(index);
        spot.is_done = spot.is_done && is_done;
        let front = map.model.markers.get(spot.front).map_or(0, urgency_of);
        if urgency_of(marker) > front
        {
            spot.front = index;
        }
    }
    for place in counted
    {
        if let Some(spot) = spots.get_mut(place)
        {
            spot.missing = map.model.tally(spot.items.iter().filter_map(|index| return map.model.markers.get(*index))).open();
        }
    }
    return spots;
}

/// The size of the picture on the screen at the nearest half doubling of the
/// zoom below `zoom`, so bubbles stay as they are while the map moves a little.
fn steady_size(placed: Rect, zoom: f32) -> Vec2
{
    let step = ((zoom.log2() * 2.0).floor() / 2.0).exp2();
    return vec2(placed.width() * step / zoom, placed.height() * step / zoom);
}

/// Put places that are close to each other on a picture of `size` together. What
/// is done or hidden makes no crowd: it is small, and lies between the others. The
/// bubbles make room for the marks of the `players`.
fn grouped(spots: Vec<Spot>, size: Vec2, players: &[Pos2]) -> (Vec<Spot>, Vec<Bubble>)
{
    let apart = |one: Pos2, other: Pos2| return vec2((one.x - other.x) * size.x, (one.y - other.y) * size.y).length();
    let (quiet, open): (Vec<Spot>, Vec<Spot>) = spots.into_iter().partition(|spot| return spot.is_faded || spot.is_done);
    let mut bubbles: Vec<Bubble> = Vec::new();
    for spot in open
    {
        let near = bubbles.iter_mut().map(|bubble| return (apart(bubble.middle, spot.at), bubble));
        let nearest = near.filter(|(distance, _)| return *distance <= GROUP_REACH).min_by(|left, right| return left.0.total_cmp(&right.0));
        match nearest
        {
            Some((_, bubble)) => bubble.add(spot),
            None => bubbles.push(Bubble { middle: spot.at, spots: vec![spot] }),
        }
    }
    let (mut bubbles, few): (Vec<Bubble>, Vec<Bubble>) = bubbles.into_iter().partition(|bubble| return bubble.spots.len() >= LEAST_GROUP);
    for bubble in &mut bubbles
    {
        for player in players
        {
            bubble.middle = beside(bubble.middle, *player, bubble_radius(bubble) + PLAYER_ROOM, size);
        }
    }
    let mut bubbles = without_overlap(bubbles, apart);
    let mut single = Vec::new();
    for spot in few.into_iter().flat_map(|bubble| return bubble.spots).chain(quiet)
    {
        // What a bubble would cover belongs to it, and leaves it where it is.
        let over = bubbles.iter_mut().filter(|_| return !spot.is_faded);
        match over.into_iter().find(|bubble| return apart(bubble.middle, spot.at) <= bubble_radius(bubble) + COVERED)
        {
            Some(bubble) => bubble.spots.push(spot),
            None => single.push(spot),
        }
    }
    return (single, bubbles);
}

/// `middle` moved away from `mark` until it is as far from it as `room` on a
/// picture of `size`.
fn beside(middle: Pos2, mark: Pos2, room: f32, size: Vec2) -> Pos2
{
    let away = vec2((middle.x - mark.x) * size.x, (middle.y - mark.y) * size.y);
    let far = away.length();
    if far >= room || size.min_elem() <= 0.0
    {
        return middle;
    }
    let direction = if far > 0.5 { vec2(away.x / far, away.y / far) } else { vec2(0.0, -1.0) };
    return pos2(mark.x + direction.x * room / size.x, mark.y + direction.y * room / size.y);
}

/// Make one of bubbles that would lie on each other.
fn without_overlap(mut bubbles: Vec<Bubble>, apart: impl Fn(Pos2, Pos2) -> f32) -> Vec<Bubble>
{
    let mut kept: Vec<Bubble> = Vec::new();
    while let Some(mut bubble) = bubbles.pop()
    {
        // One that has grown may lie on another one now.
        while let Some(at) = kept.iter().position(|other| {
            return apart(bubble.middle, other.middle) < bubble_radius(&bubble) + bubble_radius(other) + BUBBLE_GAP;
        })
        {
            bubble.join(kept.swap_remove(at));
        }
        kept.push(bubble);
    }
    return kept;
}

fn bubble_radius(bubble: &Bubble) -> f32
{
    // cast: allow a map has far fewer places than an f32 counts exactly
    let open = bubble.spots.iter().filter(|spot| return !spot.is_done).count().max(1) as f32;
    return (SMALLEST_BUBBLE + open.log2() * 1.8).min(LARGEST_BUBBLE);
}

/// The number of items that are left, in a ring of the colours of their
/// categories. Of each colour the part that can be done now is full and the rest
/// dull, as on the single marks. The green part of the ring is what is done.
/// `near` says how far the pointer has woken it, `grown` how far it has grown in.
fn draw_bubble(painter: &egui::Painter, map: &ShownMap, bubble: &Bubble, point: Pos2, [near, grown]: [f32; 2])
{
    let radius = bubble_radius(bubble) * grown + HOVER_GROWTH * near;
    let shares = shares_of(map, bubble);
    let all: usize = shares.iter().map(|share| return share.tally.total).sum();
    let open: usize = shares.iter().map(|share| return share.tally.left()).sum();
    let has_now = shares.iter().any(|share| return share.now > 0) || open == 0;
    let dull = if has_now { 0.0 } else { WAITING };
    painter.circle_filled(pos2(point.x, point.y + 1.5), radius + 2.0, Color32::from_black_alpha(100));
    painter.circle_filled(point, radius, PLATE);
    let parts = shares.iter().map(|share| return ([share.now, share.tally.left().saturating_sub(share.now)], category_color(share.index)));
    let done = ([all.saturating_sub(open), 0], theme::mixed(state_color(MarkerState::Done), PLATE, dull));
    let parts = parts.chain([done]).filter(|([full, waits], _)| return full.saturating_add(*waits) > 0);
    let gap = if parts.clone().count() > 1 { RING_GAP } else { 0.0 };
    let mut from = -0.25;
    for ([full, waits], color) in parts
    {
        let to = from + share_of(full.saturating_add(waits), all);
        let (first, last) = (from + gap / 2.0, (to - gap / 2.0).max(from + gap / 2.0));
        let turn = egui::lerp(first..=last, share_of(full, full.saturating_add(waits)));
        for (count, ends, color) in [(full, [first, turn], color), (waits, [turn, last], theme::mixed(color, PLATE, WAITING))]
        {
            if count > 0
            {
                painter.add(egui::Shape::line(arc(point, radius - BUBBLE_RING / 2.0, ends[0], ends[1]), Stroke::new(BUBBLE_RING, color)));
            }
        }
        from = to;
    }
    let font = theme::strong_font(&painter.ctx().style(), radius * 0.78);
    painter.text(point, egui::Align2::CENTER_CENTER, open, font, theme::mixed(PLATE_TEXT, PLATE, dull * 0.6));
    if near > 0.0
    {
        painter.circle_stroke(point, radius + 2.5, Stroke::new(1.5_f32, Color32::WHITE.gamma_multiply(near)));
    }
}

pub(super) fn draw_marker(painter: &egui::Painter, map: &ShownMap, marker: &MapMarker, point: Pos2, radius: f32)
{
    if let Some(ring) = ending_ring(marker)
    {
        painter.circle_stroke(point, radius + 3.0, ring);
    }
    look_of_marker(map, marker).paint_marker(painter, point, radius, Standing::of(marker));
}

/// The colour and the sign of one item. The game may have an icon for it, or for the
/// one who gives it.
pub(super) fn look_of_marker<'m>(map: &'m ShownMap, marker: &'m MapMarker) -> CategoryLook<'m>
{
    return look_of(map, &marker.category).with_icon(marker.icon.as_deref());
}

/// The colour and the sign of a category.
pub(super) fn look_of<'m>(map: &'m ShownMap, category: &str) -> CategoryLook<'m>
{
    let symbol = map.model.layout.symbols.get(category).map(String::as_str);
    let icon = map.icons.as_ref().and_then(|icons| return icons.of_category(category));
    return CategoryLook::new(map.category_index(category), symbol).with_icon(icon);
}

/// A bubble as a sample: what is left of the first categories of the map.
pub(super) fn draw_sample_bubble(painter: &egui::Painter, map: &ShownMap, at: Pos2)
{
    let mut spots: Vec<Spot> = Vec::new();
    let mut categories: Vec<&str> = Vec::new();
    let all = || return map.model.markers.iter().enumerate();
    for (index, marker) in all().filter(|(_, marker)| return marker.can_be_done_now()).chain(all())
    {
        if categories.len() < SAMPLE_CATEGORIES && !categories.contains(&marker.category.as_str())
        {
            categories.push(&marker.category);
            spots.push(Spot { at, front: index, items: vec![index], missing: 1, is_faded: false, is_done: false });
        }
    }
    draw_bubble(painter, map, &Bubble { middle: at, spots }, at, [0.0, SAMPLE_SIZE]);
}

/// How many items are missing at a place that has several.
pub(super) fn draw_count(painter: &egui::Painter, point: Pos2, count: usize)
{
    let font = theme::strong_font(&painter.ctx().style(), theme::TINY_SIZE);
    let galley = painter.layout_no_wrap(count.to_string(), font, PLATE_TEXT);
    let plate = Rect::from_center_size(point, vec2((galley.size().x + 7.0).max(15.0), 15.0));
    painter.rect(plate, 7.5, PLATE, Stroke::new(1.0_f32, PLATE_TEXT), egui::StrokeKind::Inside);
    let middle = Align2::CENTER_CENTER.anchor_size(plate.center(), galley.size());
    painter.galley(middle.min, galley, PLATE_TEXT);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    const PLACED: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(400.0, 400.0) };

    fn spot(front: usize, x: f32, y: f32) -> Spot
    {
        return Spot { at: pos2(x, y), front, items: vec![front], missing: 1, is_faded: false, is_done: false };
    }

    #[test]
    fn a_shared_place_stands_for_the_category_that_is_brought_out()
    {
        let map = sample_map();
        let category = |index: usize| return map.model.markers.get(index).expect("a marker").category.as_str();
        let other = (1..map.model.markers.len()).find(|index| return category(*index) != category(0)).expect("a second category");
        let shared = Spot { items: vec![0, other], ..spot(0, 0.5, 0.5) };
        let context = egui::Context::default();
        let brought_out = |pointed: Option<&str>| {
            let spotlight = Spotlight::follow(&context, pointed, [category(0), category(other)].into_iter());
            return shared.brought_out(&spotlight, &map).map(|(marker, out)| return (marker.category.clone(), out));
        };
        assert_eq!(brought_out(None), None);
        // The way there is drawn in the frames that follow.
        let _ = brought_out(Some(category(other)));
        for frame in 1..=4
        {
            let time = Some(f64::from(frame));
            let _ = context.run(egui::RawInput { time, ..Default::default() }, |_| return);
        }
        let (now, out) = brought_out(Some(category(other))).expect("one category is out");
        assert_eq!((now.as_str(), out > 0.0), (category(other), true));
    }

    #[test]
    fn few_places_on_a_large_map_get_larger_markers()
    {
        let sizes = [(1280.0, 59), (1280.0, 300), (860.0, 590)].map(|(side, places)| return roomy_marker(Vec2::splat(side), places));
        assert!(sizes.is_sorted_by(|larger, smaller| return larger > smaller), "{sizes:?}");
        assert!(sizes.iter().all(|size| return (SMALLEST_MARKER..=ROOMY_MARKER).contains(size)), "{sizes:?}");
        assert!((SMALLEST_MARKER..=ROOMY_MARKER).contains(&roomy_marker(Vec2::ZERO, 0)));
    }

    #[test]
    fn three_places_in_a_crowd_are_one_bubble_and_two_stay_apart()
    {
        let crowd = vec![spot(0, 0.50, 0.50), spot(1, 0.52, 0.50), spot(2, 0.50, 0.53), spot(3, 0.90, 0.10), spot(4, 0.92, 0.10)];
        let (single, bubbles) = grouped(crowd.clone(), PLACED.size(), &[]);
        assert_eq!(single.iter().map(|spot| return spot.front).collect::<Vec<_>>(), [3, 4]);
        let [bubble] = bubbles.as_slice() else
        {
            panic!("one bubble, not {}", bubbles.len());
        };
        assert_eq!(bubble.items().collect::<Vec<_>>(), [0, 1, 2]);
        assert!(bubble.part().contains(bubble.middle));
        // Ten times as large they do not touch any more.
        assert!(grouped(crowd, PLACED.size() * 10.0, &[]).1.is_empty());
    }

    #[test]
    fn what_is_done_makes_no_crowd_and_lies_under_the_bubble_that_covers_it()
    {
        let done = |front: usize, x: f32, y: f32| return Spot { missing: 0, is_done: true, ..spot(front, x, y) };
        let fronts = |spots: &[Spot]| return spots.iter().map(|spot| return spot.front).collect::<Vec<_>>();
        let (single, bubbles) = grouped(vec![spot(0, 0.5, 0.5), done(1, 0.51, 0.5), done(2, 0.5, 0.51), done(3, 0.5, 0.49)], PLACED.size(), &[]);
        assert_eq!((fronts(&single), bubbles.len()), (vec![0, 1, 2, 3], 0), "one thing to do is shown as what it is");

        let crowd = vec![spot(0, 0.5, 0.5), spot(1, 0.52, 0.5), spot(2, 0.48, 0.5), done(3, 0.5, 0.52), done(4, 0.5, 0.7)];
        let (single, bubbles) = grouped(crowd, PLACED.size(), &[]);
        assert_eq!(fronts(&single), [4]);
        let [bubble] = bubbles.as_slice() else
        {
            panic!("one bubble, not {}", bubbles.len());
        };
        assert_eq!(bubble.items().collect::<Vec<_>>(), [0, 1, 2, 3]);
        assert!(bubble.middle.distance(pos2(0.5, 0.5)) < 1.0e-6, "what is done moves it nowhere");
    }

    #[test]
    fn a_bubble_makes_room_for_the_mark_of_the_player()
    {
        let crowd = vec![spot(0, 0.5, 0.5), spot(1, 0.52, 0.5), spot(2, 0.48, 0.5)];
        for player in [pos2(0.5, 0.5), pos2(0.51, 0.5), pos2(0.5, 0.46)]
        {
            let (_, bubbles) = grouped(crowd.clone(), PLACED.size(), &[player]);
            let bubble = bubbles.first().expect("one bubble");
            let far = (bubble.middle - player).length() * PLACED.width();
            assert!(far + 0.01 >= bubble_radius(bubble) + PLAYER_ROOM, "{player:?}: {far}");
        }
    }

    #[test]
    fn bubbles_do_not_lie_on_each_other()
    {
        // Two crowds, each too wide to take in the other one place by place.
        let row = |first: usize, x: f32| return [0.0, 0.01, 0.02].map(|down| return spot(first, x, 0.5 + down));
        let crowds: Vec<Spot> = row(0, 0.40).into_iter().chain(row(1, 0.49)).chain(row(2, 0.80)).collect();
        let (_, bubbles) = grouped(crowds, vec2(300.0, 300.0), &[]);
        let mut sizes: Vec<usize> = bubbles.iter().map(|bubble| return bubble.spots.len()).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [3, 6]);
    }

    #[test]
    fn bubbles_stay_while_the_map_moves_a_little()
    {
        let size = |zoom: f32| return steady_size(Rect::from_min_size(pos2(7.0, 9.0), PLACED.size() * zoom), zoom);
        assert!((size(1.45) - size(2.0_f32.sqrt() + 0.001)).length() < 0.01);
        assert!((size(2.1) - PLACED.size() * 2.0).length() < 0.01);
    }

    #[test]
    fn the_place_under_the_pointer_is_the_nearest_one()
    {
        let map = sample_map();
        let marks = Marks::lay_out(&MapPanelState::default(), &map, PLACED, 1.0);
        assert_eq!(marks.spots.len(), 3, "a marker without a place is only listed");
        assert_eq!(marks.at(pos2(303.0, 98.0)), Some(Hit::Marker(1)));
        assert_eq!(marks.at(pos2(20.0, 390.0)), None);
    }

    #[test]
    fn the_name_at_a_marker_covers_neither_it_nor_another_place_for_a_name()
    {
        let (point, radius) = (pos2(200.0, 100.0), 14.0);
        let places = name_places(point, radius, vec2(60.0, 16.0));
        let mark = Rect::from_center_size(point, Vec2::splat(radius * 2.0));
        for (index, place) in places.iter().enumerate()
        {
            assert!(!place.intersects(mark), "{place:?} lies on the marker");
            assert!(places.iter().skip(index + 1).all(|other| return !place.intersects(*other)));
        }
        assert!(places[0].top() > mark.bottom(), "below is tried first");
    }

    #[test]
    fn a_missing_item_stands_for_its_place()
    {
        let mut map = sample_map();
        let place = map.model.markers.get(1).and_then(|marker| return marker.world);
        for marker in &mut map.model.markers
        {
            marker.world = place;
        }
        let spots = spots(&MapPanelState::default(), &map);
        let [spot] = spots.as_slice() else
        {
            panic!("one place, not {}", spots.len());
        };
        assert_eq!((spot.front, spot.items.len(), spot.missing), (1, 4, 2));
    }

    #[test]
    fn what_the_save_only_counts_is_left_by_that_count_in_badges_and_bubbles()
    {
        let map = super::super::category_list::tests::counted_map();
        let spots = spots(&MapPanelState::default(), &map);
        let tags = spots.iter().find(|spot| return spot.items == [0, 1]).expect("both tags are at one place");
        assert_eq!(tags.missing, 1);
        let shares = shares_of(&map, &Bubble { middle: tags.at, spots: vec![tags.clone()] });
        assert_eq!(shares.iter().map(|share| return (share.tally.left(), share.tally.total)).collect::<Vec<_>>(), [(1, 2)]);
    }

    #[test]
    fn a_bubble_says_what_is_left_of_each_category()
    {
        let map = sample_map();
        let bubble = Bubble { middle: pos2(0.5, 0.5), spots: vec![spot(0, 0.5, 0.5), spot(1, 0.5, 0.5), spot(2, 0.5, 0.5)] };
        let shares = shares_of(&map, &bubble);
        let told: Vec<(&str, usize, usize)> = shares.iter().map(|share| return (share.id.as_str(), share.tally.left(), share.tally.total)).collect();
        // As much is left of both, and this map has no checklist that orders them.
        assert_eq!(told, [("jumps", 1, 1), ("tags", 1, 2)]);
    }
}
