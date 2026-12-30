//! The markers on the map: one badge for each place, and one bubble for places
//! that would lie on top of each other.

use eframe::egui::{self, Align2, Color32, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use super::super::motion::time_for;
use super::bubble::draw_bubble;
use super::category_spotlight::Spotlight;
use super::found_places::{self, are_few, draw_rings};
use super::canvas::PLAYER_MARK;
use super::making_room::{Asides, beside_the_player};
use super::mark_motion::{Homes, Travel, beat};
use super::next_places::next_on_map;
use super::next_tag::NEXT_COLOR;
use super::person_names::PersonNames;
use super::venue_marks::look_of_places;
use super::super::state_marks::{CategoryLook, Standing, ending_ring, says_what_waits};
use super::super::super::theme;
use super::super::super::window::{MapPanelState, ShownMap, VenueKind};
use crate::capabilities::search_words::SearchWords;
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
/// The same where nothing can be done yet: there a few large ones say enough.
const WAITING_REACH: f32 = 62.0;
/// Two places beside each other can still be told apart.
const LEAST_GROUP: usize = 3;
/// From this zoom on, every place is drawn by itself.
const UNGROUPED_ZOOM: f32 = 7.0;

const SMALLEST_BUBBLE: f32 = 14.0;
const LARGEST_BUBBLE: f32 = 25.0;
/// The size of a bubble in which all has to wait, by that of one with something to do.
const WAITING_SIZE: f32 = 0.8;
/// The room between two bubbles, and around the mark of the player.
const BUBBLE_GAP: f32 = 1.0;
const PLAYER_ROOM: f32 = 13.0;
/// A single place this close to the edge of a bubble is covered by it.
const COVERED: f32 = 3.0;

/// How far the largest of the marks reaches, a picture of the game, by the radius of a
/// marker, and how far one that is done does.
const MARKER_EXTENT: f32 = 1.25;
const DONE_EXTENT: f32 = 0.6;
/// From here on the map is close enough for every mark to be as strong as it can be. From
/// afar what can be done now stands out, what has to wait is this much of it, and what is
/// done this much and this large.
const CLOSE_ZOOM: f32 = 3.5;
const WAITING_FROM_AFAR: f32 = 0.72;
const DONE_FROM_AFAR: f32 = 0.62;
const DONE_SIZE_FROM_AFAR: f32 = 0.7;

/// How far the shade of a bubble reaches beyond it.
const BUBBLE_SHADE: f32 = 2.0;
/// The plate with the number of items at one place.
const COUNT_SIDE: f32 = 15.0;
/// A mark with this radius has room for that number on its corner.
const COUNT_ON_IT: f32 = 13.0;

pub(super) const PLATE: Color32 = Color32::from_rgb(20, 25, 33);
pub(super) const PLATE_TEXT: Color32 = Color32::from_rgb(238, 242, 248);

/// One place with the items that are shown there.
#[derive(Clone, Debug)]
pub(super) struct Spot
{
    /// On the picture, 0 to 1 on both axes.
    pub(super) at: Pos2,
    /// The item that stands for the place, by its place in the model's list.
    pub(super) front: usize,
    /// The items here, shared so that the layout of a frame can be read again without
    /// copying every place's list.
    pub(super) items: Arc<Vec<usize>>,
    /// How many of them are missing, or may be.
    missing: usize,
    /// The user hid everything here, and it still shows through.
    pub(super) is_faded: bool,
    /// Nothing is left to do here.
    pub(super) is_done: bool,
    /// Something is, and none of it now.
    is_waiting: bool,
    /// How large it is drawn, of its usual size: less where a camera sees it in the distance.
    size: f32,
}

impl Spot
{
    /// The item here whose category is brought out the furthest, and how far.
    fn brought_out<'m>(&self, spotlight: &Spotlight, map: &'m ShownMap) -> Option<(&'m MapMarker, f32)>
    {
        let mut furthest: Option<(&MapMarker, f32)> = None;
        let items = std::iter::once(&self.front).chain(self.items.iter());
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

impl Spot
{
    /// A place of the legend, with one item to do now or later.
    pub(super) fn sample(at: Pos2, item: usize, is_waiting: bool) -> Self
    {
        return Self { at, front: item, items: Arc::new(vec![item]), missing: 1, is_faded: false, is_done: false, is_waiting, size: 1.0 };
    }
}

/// Places that would cover each other, drawn as one.
#[derive(Clone, Debug)]
pub(super) struct Bubble
{
    pub(super) middle: Pos2,
    /// The places in it, shared so that reading the cached layout again copies no lists.
    pub(super) spots: Arc<Vec<Spot>>,
}

impl Bubble
{
    fn add(&mut self, spot: Spot)
    {
        // cast: allow a map has far fewer places than an f32 counts exactly
        let count = self.spots.len() as f32;
        self.middle = self.middle.lerp(spot.at, 1.0 / (count + 1.0));
        Arc::make_mut(&mut self.spots).push(spot);
    }

    /// Whether nothing in it can be done now, and something later.
    pub(super) fn is_waiting(&self) -> bool
    {
        let rests = |spot: &Spot| return spot.is_waiting || spot.is_done || spot.is_faded;
        return self.spots.iter().any(|spot| return spot.is_waiting) && self.spots.iter().all(rests);
    }

    /// Take in the places of another one.
    fn join(&mut self, other: Self)
    {
        // cast: allow a map has far fewer places than an f32 counts exactly
        let [own, others] = [self.spots.len() as f32, other.spots.len() as f32];
        self.middle = self.middle.lerp(other.middle, others / (own + others));
        match Arc::try_unwrap(other.spots)
        {
            Ok(spots) => Arc::make_mut(&mut self.spots).extend(spots),
            Err(shared) => Arc::make_mut(&mut self.spots).extend(shared.iter().cloned()),
        }
    }

    /// The part of the picture its places are in.
    pub(super) fn part(&self) -> Rect
    {
        let mut part = Rect::from_min_max(self.middle, self.middle);
        for spot in self.spots.iter()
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
#[derive(Clone)]
pub(super) struct Marks
{
    pub(super) spots: Vec<Spot>,
    pub(super) bubbles: Vec<Bubble>,
    /// The categories that have a place on the map, for the list to bring them out.
    drawn_categories: Arc<BTreeSet<String>>,
    /// Where each item is drawn, for the marks to go on from there when the layout changes.
    homes: Arc<Homes>,
    placed: Rect,
    radius: f32,
    /// How near the map is, from 0 with all of it in sight to 1.
    closeness: f32,
    /// The map is close enough for a name under each marker.
    pub(super) is_named: bool,
    /// They are the few that were asked for: each has a ring and its own name.
    pub(super) are_few: bool,
    /// Where the selected marker is, which is drawn larger and above all others.
    chosen: Option<Pos2>,
    /// The item to go to next, by its number in the model, and where it is.
    next: Option<(usize, Pos2)>,
    /// How far the single marks go aside for each other.
    asides: Asides,
    travel: Travel,
    /// Told from their places, for marks that a camera sees.
    seen_as: Option<u64>,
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

/// What a camera sees so many times as far away as the place it looks at is far off.
const IN_THE_DISTANCE: f32 = 1.5;
/// Marks there are at least so many times their radius apart.
const APART_IN_THE_DISTANCE: f32 = 1.9;
/// What opens later has so many times that room: far away it would fill the horizon.
const APART_WHEN_WAITING: f32 = 1.7;
/// A mark twice as far away as another one is so many times as large: less than it would be
/// in the world, or nobody could read it any more.
const SMALLER: f32 = 0.45;
/// Between these sizes, of the usual one. What cannot be done now gets smaller still.
const SIZES: std::ops::RangeInclusive<f32> = 0.64..=1.12;
const SIZE_WHEN_RESTING: f32 = 0.86;
/// From this size on a mark says how many things there are at its place.
const SIZE_WITH_COUNT: f32 = 0.8;

/// How large a mark is that a camera sees so many times as far away as what it looks at.
fn size_in_the_distance(away: f32, rests: bool) -> f32
{
    let size = away.max(0.1).powf(-SMALLER).clamp(*SIZES.start(), *SIZES.end());
    // Smaller than the smallest one nobody would make out the icon.
    return if rests && away > 1.0 { (size * SIZE_WHEN_RESTING).max(*SIZES.start()) } else { size };
}

/// A fingerprint of everything [`Marks::lay_out`] reads beside the map and the view: what
/// the filters, the user's choices and the pins let through.
fn key_of(panel: &MapPanelState, map: &ShownMap, placed: Rect, zoom: f32) -> u64
{
    let mut hasher = DefaultHasher::new();
    map.identity().hash(&mut hasher);
    for value in [placed.min.x, placed.min.y, placed.max.x, placed.max.y, zoom]
    {
        value.to_bits().hash(&mut hasher);
    }
    for flag in [panel.only_missing, panel.only_now, panel.ungrouped, panel.calibrating, panel.route.is_some()]
    {
        flag.hash(&mut hasher);
    }
    panel.hidden_categories.len().hash(&mut hasher);
    for category in &panel.hidden_categories
    {
        category.hash(&mut hasher);
    }
    for text in [panel.person.as_deref(), panel.character.as_deref(), panel.region.as_deref(), Some(panel.search.as_str())]
    {
        text.hash(&mut hasher);
    }
    panel.pins.revision().hash(&mut hasher);
    match &panel.changes
    {
        Some(changes) =>
        {
            true.hash(&mut hasher);
            for marker in changes.shown_markers()
            {
                marker.hash(&mut hasher);
            }
        }
        None => false.hash(&mut hasher),
    }
    match &panel.selected
    {
        Some(selected) =>
        {
            true.hash(&mut hasher);
            selected.category.hash(&mut hasher);
            selected.item.hash(&mut hasher);
        }
        None => false.hash(&mut hasher),
    }
    panel.goals.len().hash(&mut hasher);
    for goal in &panel.goals
    {
        goal.hash(&mut hasher);
    }
    return hasher.finish();
}

impl Marks
{
    /// The layout of this frame, or the one worked out before when every thing it is made
    /// from is the same: the map, where the picture lies, the zoom, and what the filters and
    /// the user's choices let through. A frame that only moves the player's own mark or the
    /// pointer reads the same layout again.
    pub(super) fn cached(context: &egui::Context, panel: &MapPanelState, map: &ShownMap, placed: Rect, zoom: f32) -> Self
    {
        let layout_key = key_of(panel, map, placed, zoom);
        let id = egui::Id::new("map_marks_layout");
        if let Some((kept, marks)) = context.data(|data| return data.get_temp::<(u64, Marks)>(id))
            && kept == layout_key
        {
            return marks;
        }
        let marks = Self::lay_out(panel, map, placed, zoom);
        context.data_mut(|data| data.insert_temp(id, (layout_key, marks.clone())));
        return marks;
    }

    /// `placed` is where the picture lies on the screen at `zoom`.
    pub(super) fn lay_out(panel: &MapPanelState, map: &ShownMap, placed: Rect, zoom: f32) -> Self
    {
        let spots = spots(panel, map);
        let are_few = are_few(panel, spots.iter().filter(|spot| return !spot.is_faded).count());
        let is_grouped = !are_few && !panel.ungrouped && !panel.calibrating && panel.route.is_none() && zoom < UNGROUPED_ZOOM;
        let least = if panel.ungrouped { CROWDED_MARKER } else { roomy_marker(vec2(placed.width() / zoom, placed.height() / zoom), spots.len()) };
        let radius = (least + zoom - 1.0).clamp(least, LARGEST_MARKER);
        let chosen = panel.selected_marker(map).and_then(|marker| return map.place(marker));
        let chosen_reach = chosen_radius(radius) + CHOSEN_RING + CHOSEN_LINE;
        // Those few are all what was looked for.
        let next = next_on_map(panel, map).filter(|(_, at)| return !are_few && Some(*at) != chosen && spots.iter().any(|spot| return spot.at == *at));
        let standing_out: Vec<(Pos2, f32)> = chosen.map(|at| return (at, chosen_reach)).into_iter().chain(next.map(|(_, at)| return (at, next_reach(radius)))).collect();
        let players: Vec<Pos2> = map.model.players.iter().filter_map(|player| return map.place_of(player.world)).collect();
        let (spots, bubbles) = if is_grouped
        {
            let kept_free: Vec<(Pos2, f32)> = players.iter().map(|at| return (*at, PLAYER_ROOM)).chain(standing_out.iter().copied()).collect();
            // These are on no bubble's account: they stand there by themselves.
            let (its_own, others): (Vec<Spot>, Vec<Spot>) = spots.into_iter().partition(|spot| return standing_out.iter().any(|(at, _)| return *at == spot.at));
            let (mut single, bubbles) = grouped(others, steady_size(placed, zoom), &kept_free);
            single.extend(its_own);
            (single, bubbles)
        }
        else
        {
            (spots, Vec::new())
        };
        // What was asked for does not step back, however far away the map is.
        let closeness = if are_few { 1.0 } else { ((zoom - 1.0) / (CLOSE_ZOOM - 1.0)).clamp(0.0, 1.0) };
        // The way of a route leads to the places themselves, and so does a mark that is moved.
        let asides = if panel.route.is_some() || panel.calibrating { Asides::default() } else { asides_of(&spots, &bubbles, (placed, radius), (&standing_out, &players)) };
        let drawn_categories = drawn_categories_of(&spots, &bubbles, map);
        let single = spots.iter().flat_map(|spot| return spot.items.iter().map(|item| return (*item, spot.at)));
        let together = bubbles.iter().flat_map(|bubble| return bubble.items().map(|item| return (item, bubble.middle)));
        let homes: Homes = single.chain(together).collect();
        return Self {
            spots,
            bubbles,
            drawn_categories: Arc::new(drawn_categories),
            homes: Arc::new(homes),
            placed,
            radius,
            closeness,
            is_named: are_few || zoom >= NAMED_ZOOM,
            are_few,
            chosen,
            next,
            asides,
            travel: Travel::default(),
            seen_as: None,
        };
    }

    /// Let the marks come to their places from where they were drawn before.
    pub(super) fn moving(mut self, context: &egui::Context, map: &ShownMap) -> Self
    {
        let picture = map.picture.as_ref().map_or(0, |picture| return Arc::as_ptr(picture).addr());
        self.travel = Travel::follow(context, picture, Arc::clone(&self.homes));
        self.asides = self.asides.eased(context, (egui::Id::new("map_marks_aside"), picture));
        self.radius = context.animate_value_with_time(egui::Id::new("map_marker_radius"), self.radius, time_for(context, RESIZE_SECONDS));
        return self;
    }

    /// The same marks as a camera sees them that stands somewhere in the world: `seen` says
    /// where on the `canvas` a place of the map is, 0 to 1 on both axes, and how many times as
    /// far away as what is looked at. What it does not see is left out, and so is what lies in
    /// the distance behind something else: all of it would stand on each other there.
    pub(super) fn seen_through(mut self, canvas: Rect, seen: impl Fn(Pos2) -> Option<(Pos2, f32)>) -> Self
    {
        let on_canvas = |at: Pos2| return seen(at).map(|(at, _)| return at);
        (self.chosen, self.next) = (self.chosen.and_then(on_canvas), self.next.and_then(|(item, at)| return Some((item, on_canvas(at)?))));
        (self.placed, self.asides) = (canvas, Asides::default());
        let kept_anyway: Vec<Pos2> = self.chosen.into_iter().chain(self.next.map(|(_, at)| return at)).collect();
        let mut taken: Vec<Pos2> = Vec::new();
        let mut has_room = |at: Pos2, away: f32, (is_done, is_waiting): (bool, bool)| {
            let apart = self.radius * size_in_the_distance(away, is_done || is_waiting) * APART_IN_THE_DISTANCE * if is_waiting { APART_WHEN_WAITING } else { 1.0 };
            let point = canvas.lerp_inside(at.to_vec2());
            let is_far = away > IN_THE_DISTANCE;
            if !kept_anyway.contains(&at) && is_far && (is_done || taken.iter().any(|other| return other.distance_sq(point) < apart * apart))
            {
                return false;
            }
            taken.push(point);
            return true;
        };
        let mut bubbles: Vec<(f32, Bubble)> = Vec::new();
        for mut bubble in std::mem::take(&mut self.bubbles)
        {
            if let Some((at, away)) = seen(bubble.middle)
            {
                bubble.middle = at;
                bubbles.push((away, bubble));
            }
        }
        bubbles.sort_by(|(one, _), (other, _)| return one.total_cmp(other));
        self.bubbles = bubbles.into_iter().filter(|(away, bubble)| return has_room(bubble.middle, *away, (false, bubble.is_waiting()))).map(|(_, bubble)| return bubble).collect();
        let mut spots: Vec<(f32, Spot)> = Vec::new();
        for mut spot in std::mem::take(&mut self.spots)
        {
            if let Some((at, away)) = seen(spot.at)
            {
                spot.at = at;
                spot.size = if kept_anyway.contains(&at) { 1.0 } else { size_in_the_distance(away, spot.is_done || spot.is_waiting) };
                spots.push((away, spot));
            }
        }
        spots.sort_by(|(one, _), (other, _)| return one.total_cmp(other));
        // Behind the middle what has to wait is left out where it would only be an empty ring.
        spots.retain(|(away, spot)| return *away <= 1.0 || !spot.is_waiting || kept_anyway.contains(&spot.at) || says_what_waits(self.radius * spot.size));
        self.spots = spots.into_iter().filter(|(away, spot)| return has_room(spot.at, *away, (spot.is_done, spot.is_waiting))).map(|(_, spot)| return spot).collect();
        // What is near is drawn last, over the rest.
        self.spots.reverse();
        self.bubbles.reverse();
        let mut places = DefaultHasher::new();
        for at in self.spots.iter().map(|spot| return spot.at).chain(self.bubbles.iter().map(|bubble| return bubble.middle))
        {
            [at.x.to_bits(), at.y.to_bits()].hash(&mut places);
        }
        self.seen_as = Some(places.finish());
        return self;
    }

    /// The parts of the screen that the marks take, for names to stay clear of. What
    /// is done lies below the names, see [`Self::draw_done`].
    pub(super) fn covered(&self, canvas: Rect) -> Vec<Rect>
    {
        let around = |at: Pos2, radius: f32| return Rect::from_center_size(at, Vec2::splat(radius * 2.0));
        let singles = self.spots.iter().filter(|spot| return !spot.is_faded && !spot.is_done).flat_map(|spot| {
            let point = self.point_of(spot.at);
            let count = (spot.missing > 1).then(|| return around(count_place(point, self.radius), COUNT_SIDE / 2.0));
            return std::iter::once(around(point, self.reach().max(self.radius * MARKER_EXTENT))).chain(count);
        });
        let bubbles = self.bubbles.iter().map(|bubble| return around(self.on_screen(bubble.middle), bubble_radius(bubble) + BUBBLE_SHADE));
        return singles.chain(bubbles).filter(|mark| return mark.intersects(canvas)).collect();
    }

    /// Where the figures of the bubbles stand. One that is half covered says a wrong count.
    pub(super) fn figures(&self) -> impl Iterator<Item = Rect>
    {
        return self.bubbles.iter().map(|bubble| {
            return Rect::from_center_size(self.on_screen(bubble.middle), Vec2::splat(bubble_radius(bubble) * FIGURE_SHARE * 2.0));
        });
    }

    /// The parts of the screen that the places take of which nothing is left. A name may
    /// lie over them, and rather stands beside them.
    pub(super) fn below_names(&self, canvas: Rect) -> impl Iterator<Item = Rect>
    {
        let done = self.spots.iter().filter(|spot| return !spot.is_faded && spot.is_done);
        let places = done.map(|spot| return Rect::from_center_size(self.point_of(spot.at), Vec2::splat(self.radius * DONE_EXTENT * 2.0)));
        return places.filter(move |mark| return mark.intersects(canvas));
    }

    /// Where the selected marker is drawn, and how far its ring reaches.
    pub(super) fn chosen(&self) -> Option<(Pos2, f32)>
    {
        return self.chosen.map(|at| return (self.point_of(at), self.chosen_radius() + CHOSEN_RING + CHOSEN_LINE / 2.0));
    }

    /// The item to go to next, where its mark is drawn, and how far its ring reaches.
    pub(super) fn next(&self) -> Option<(usize, Pos2, f32)>
    {
        return self.next.map(|(item, at)| return (item, self.point_of(at), next_reach(self.radius)));
    }

    /// The single mark that stands for this item.
    pub(super) fn mark_of(&self, item: usize) -> Option<Hit>
    {
        return self.spots.iter().find(|spot| return spot.items.contains(&item)).map(|spot| return Hit::Marker(spot.front));
    }

    fn chosen_radius(&self) -> f32
    {
        return chosen_radius(self.radius);
    }

    /// Where a place is drawn now, and how far it has grown in.
    pub(super) fn drawn(&self, spot: &Spot) -> (Pos2, f32)
    {
        let (at, grown) = self.travel.now(spot.items.first().copied().unwrap_or(spot.front), spot.at);
        return (self.asides.aside(spot.at, self.on_screen(at)), grown);
    }

    pub(super) fn radius(&self) -> f32
    {
        return self.radius;
    }

    /// How far a mark reaches with the ring that it may have.
    pub(super) fn reach(&self) -> f32
    {
        return if self.are_few { self.radius + found_places::RING } else { self.radius };
    }

    pub(super) fn on_screen(&self, at: Pos2) -> Pos2
    {
        return self.placed.lerp_inside(at.to_vec2());
    }

    /// Where the mark of this place of the picture is drawn, which may have made room for
    /// another one.
    pub(super) fn point_of(&self, at: Pos2) -> Pos2
    {
        return self.asides.aside(at, self.on_screen(at));
    }

    /// Another number whenever a mark could be another one than a moment ago, though it goes by
    /// the same place in the list: on a map of another size, or when the camera moved.
    pub(super) fn drawn_as(&self) -> u64
    {
        return self.seen_as.unwrap_or_else(|| {
            let mut size = DefaultHasher::new();
            [self.placed.width().to_bits(), self.placed.height().to_bits()].hash(&mut size);
            return size.finish();
        });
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
                let Some(place) = self.spots.iter().find(|spot| return spot.front == front).map(|spot| return self.point_of(spot.at)) else
                {
                    return Vec::new();
                };
                let here = self.spots.iter().filter(|spot| return self.point_of(spot.at).distance(place) < self.radius);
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
                    draw_count_of(painter, (point, radius), open);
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
        return Some(Rect::from_center_size(self.point_of(at), Vec2::splat(radius * 2.0)));
    }

    /// What is under the pointer. Of two places it is the nearer one, and a
    /// place comes before a bubble.
    pub(super) fn at(&self, pointer: Pos2) -> Option<Hit>
    {
        let near = |at: Pos2, reach: f32| -> Option<f32> {
            let distance = self.point_of(at).distance(pointer);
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
    pub(super) fn draw_done(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, hovered: Option<Hit>) -> Spotlight
    {
        let spotlight = self.spotlight(painter.ctx(), panel, map);
        self.draw_places(painter, panel, map, (&spotlight, hovered), true);
        return spotlight;
    }

    /// Bubbles lie below single places, done places below those with something
    /// left, and the selected marker on top of all. `spotlight` is the one of the
    /// done places drawn before, worked out once for the frame.
    pub(super) fn draw(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, people: &PersonNames<'_>, hovered: Option<Hit>, spotlight: &Spotlight)
    {
        let area = painter.clip_rect().expand(LARGEST_BUBBLE);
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
        // Under the marks, whose figures stand on their rims.
        if self.are_few
        {
            draw_rings(painter, self, map, &spotlight);
        }
        self.draw_places(painter, panel, map, (spotlight, hovered), false);
        self.draw_next(painter, map, spotlight);
        people.draw(painter, self, spotlight);
        if let Some((marker, at)) = panel.selected_marker(map).zip(self.chosen)
        {
            let (point, radius) = (self.point_of(at), self.chosen_radius());
            if let Some(part) = beat(painter.ctx(), egui::Id::new("map_selected_beat"), (&marker.category, &marker.item_id))
            {
                let ring = Stroke::new(3.0 * (1.0 - part), Color32::WHITE.gamma_multiply(0.8 * (1.0 - part)));
                painter.circle_stroke(point, radius + CHOSEN_RING + part * 26.0, ring);
            }
            painter.circle_filled(point, radius + CHOSEN_RING + 1.0, Color32::from_black_alpha(90));
            painter.circle_stroke(point, radius + CHOSEN_RING, Stroke::new(CHOSEN_LINE, Color32::WHITE));
            draw_marker(painter, map, marker, point, radius);
        }
    }

    /// The mark of the place to go to next. When it becomes another one, a ring goes out
    /// from it.
    fn draw_next(&self, painter: &egui::Painter, map: &ShownMap, spotlight: &Spotlight)
    {
        let Some((marker, point, reach)) = self.next().and_then(|(item, point, reach)| return Some((map.model.markers.get(item)?, point, reach))) else
        {
            return;
        };
        let painter = &at_opacity(painter, spotlight.opacity(spotlight.on(&marker.category)));
        if let Some(part) = beat(painter.ctx(), egui::Id::new("map_next_beat"), (&marker.category, &marker.item_id))
        {
            painter.circle_stroke(point, reach + part * 22.0, Stroke::new(3.0 * (1.0 - part), NEXT_COLOR.gamma_multiply(0.8 * (1.0 - part))));
        }
        painter.circle_filled(point, reach + 1.0, Color32::from_black_alpha(110));
        painter.circle_stroke(point, reach - NEXT_LINE / 2.0, Stroke::new(NEXT_LINE, NEXT_COLOR));
        draw_marker(painter, map, marker, point, self.radius + NEXT_GROWTH);
    }

    /// The single places, either those that lie below the names or all others.
    fn draw_places(&self, painter: &egui::Painter, panel: &MapPanelState, map: &ShownMap, (spotlight, hovered): (&Spotlight, Option<Hit>), is_below: bool)
    {
        let area = painter.clip_rect().expand(LARGEST_BUBBLE);
        let near = |mark: (&str, usize), is_hovered: bool| return painter.ctx().animate_bool(egui::Id::new(("map_mark", mark)), is_hovered);
        // Only the done places lie below the names, and only a place brought out of a
        // bubble stands among those above; the rest are not worked out a second time.
        let can_lie_below = |spot: &&Spot| return spot.is_done && !spot.is_faded;
        let single = self
            .spots
            .iter()
            .filter(|spot| {
                return if is_below
                {
                    can_lie_below(spot)
                }
                else
                {
                    !can_lie_below(spot) || hovered == Some(Hit::Marker(spot.front)) || spot.brought_out(spotlight, map).is_some()
                };
            })
            .filter_map(|spot| return self.drawn_alone(spot, map, spotlight));
        let from_bubbles = if is_below { None } else { Some(self.out_of_bubbles(map, spotlight)) };
        let mut drawn: Vec<DrawnSpot<'_>> = single.chain(from_bubbles.into_iter().flatten()).collect();
        drawn.retain(|drawn| return area.contains(drawn.point) && drawn.lies_below_names(hovered) == is_below);
        if drawn.len() > 1
        {
            drawn.sort_by_cached_key(DrawnSpot::layer);
        }
        for DrawnSpot { spot, marker, point, grown, opacity, out } in drawn
        {
            let near = near(("place", spot.front), hovered == Some(Hit::Marker(spot.front)));
            // What nobody can do now steps back from afar, and wakes when somebody asks for it.
            let (least, smallest) = match (spot.is_done, spot.is_waiting)
            {
                (true, _) => (DONE_FROM_AFAR, DONE_SIZE_FROM_AFAR),
                (false, true) => (WAITING_FROM_AFAR, 1.0),
                (false, false) => (1.0, 1.0),
            };
            let awake = near.max(out).max(self.closeness);
            let painter = &at_opacity(painter, opacity * egui::lerp(least..=1.0, awake));
            let radius = self.radius * spot.size * grown * egui::lerp(smallest..=1.0, awake) + HOVER_GROWTH * near.max(out);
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
            // On a small mark in the distance it would cover the icon.
            if missing > 1 && spot.size > SIZE_WITH_COUNT
            {
                draw_count_of(painter, (point, radius), missing);
            }
        }
    }
}

/// The ring of the selected marker: how far from it, and how thick.
const CHOSEN_RING: f32 = 6.0;
const CHOSEN_LINE: f32 = 3.0;

/// How much larger the mark to go to next is, and its ring.
const NEXT_GROWTH: f32 = 2.0;
const NEXT_RING: f32 = 3.0;
const NEXT_LINE: f32 = 2.5;

fn next_reach(radius: f32) -> f32
{
    return radius * MARKER_EXTENT + NEXT_GROWTH + NEXT_RING + NEXT_LINE;
}

/// From here on a category is the one to look at.
const HALF_OUT: f32 = 0.5;

/// Marks of the category that is brought out lie this many layers above the others.
const BROUGHT_OUT: u8 = 10;

/// How much of a marker that the user hid is left to be seen.
const FADED: f32 = 0.28;

/// How much a mark grows under the pointer, in points.
pub(super) const HOVER_GROWTH: f32 = 2.5;

/// How large a marker is with the whole map in sight: the fewer places there
/// are and the larger the window is, the more of the map each of them gets.
fn roomy_marker(whole: Vec2, places: usize) -> f32
{
    // cast: allow a count of places is far below what an f32 holds exactly
    let apart = (whole.x * whole.y / places.max(1) as f32).max(0.0).sqrt();
    return (apart * MARKER_SHARE).clamp(SMALLEST_MARKER, ROOMY_MARKER);
}

/// The same painter, through which everything is this visible.
pub(super) fn at_opacity(painter: &egui::Painter, opacity: f32) -> egui::Painter
{
    let mut painter = painter.clone();
    painter.multiply_opacity(opacity);
    return painter;
}

/// From this zoom on, the missions say who gives them.
const NAMED_ZOOM: f32 = 1.9;

impl Marks
{
    /// Which of the categories and shops that are drawn the pointer brings out.
    pub(super) fn spotlight(&self, context: &egui::Context, panel: &MapPanelState, _map: &ShownMap) -> Spotlight
    {
        return Spotlight::follow(context, (panel.pointed_category.as_deref(), panel.marks_seen), self.drawn_categories.iter().map(String::as_str));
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
}

/// The categories with at least one place drawn, and the kinds of shop that draw.
fn drawn_categories_of(spots: &[Spot], bubbles: &[Bubble], map: &ShownMap) -> BTreeSet<String>
{
    let single = spots.iter().flat_map(|spot| return spot.items.iter().copied());
    let items = single.chain(bubbles.iter().flat_map(Bubble::items));
    let markers = items.filter_map(|item| return map.model.markers.get(item)).map(|marker| return marker.category.clone());
    return markers.chain(map.venues().map(VenueKind::id)).collect();
}

/// How much a marker wants to be seen: what can be done now the most.
pub(super) fn urgency_of(marker: &MapMarker) -> u8
{
    return match Standing::of(marker)
    {
        Standing::Done => 0,
        Standing::Missed => 1,
        Standing::Later | Standing::InVain => 2,
        Standing::Unknown => 3,
        Standing::Open => 4,
    };
}

/// The room that single marks make for each other, for the bubbles, for the `players` and for
/// those that are `standing_out` with their rings, which go beside a player themselves. What
/// is done is small and lies below them, and what is hidden is hardly there.
fn asides_of(spots: &[Spot], bubbles: &[Bubble], (placed, radius): (Rect, f32), (standing_out, players): (&[(Pos2, f32)], &[Pos2])) -> Asides
{
    let on_screen = |at: Pos2| return placed.lerp_inside(at.to_vec2());
    let stands_out = |spot: &Spot| return standing_out.iter().any(|(at, _)| return *at == spot.at);
    let single = spots.iter().filter(|spot| return !spot.is_done && !spot.is_faded && !stands_out(spot));
    let single: Vec<(Pos2, Pos2)> = single.map(|spot| return (spot.at, on_screen(spot.at))).collect();
    let players: Vec<(Pos2, f32)> = players.iter().map(|at| return (on_screen(*at), PLAYER_MARK + BUBBLE_GAP)).collect();
    let mut stay: Vec<(Pos2, f32)> = bubbles.iter().map(|bubble| return (on_screen(bubble.middle), bubble_radius(bubble))).collect();
    let mut its_own = Vec::new();
    for (at, reach) in standing_out
    {
        let point = on_screen(*at);
        let aside = beside_the_player((point, *reach), &players, &stay);
        its_own.push((*at, aside));
        stay.push((pos2(point.x + aside.x, point.y + aside.y), *reach));
    }
    stay.extend(players);
    let mut asides = Asides::of(&single, radius, &stay);
    for (at, aside) in its_own
    {
        asides.put(at, aside);
    }
    return asides;
}

fn spots(panel: &MapPanelState, map: &ShownMap) -> Vec<Spot>
{
    let mut spots: Vec<Spot> = Vec::new();
    let mut places: HashMap<[u64; 2], usize> = HashMap::new();
    // The places with items that the save only counts.
    let mut counted: BTreeSet<usize> = BTreeSet::new();
    // What a save has just done is there to be clicked, though the filters hide it.
    let search = panel.search.trim();
    let words = (!search.is_empty()).then(|| return SearchWords::new(search));
    let is_shown = |index: usize, marker: &MapMarker| {
        return (panel.shows_category(&marker.category) && panel.lets_through_with(map, marker, words.as_ref())) || panel.has_changed(index);
    };
    for (index, marker) in map.model.markers.iter().enumerate().filter(|(index, marker)| return is_shown(*index, marker))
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
            spots.push(Spot { at, front: index, items: Arc::new(vec![index]), missing, is_faded, is_done, is_waiting: false, size: 1.0 });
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
            (spot.items, spot.front, spot.is_faded, spot.is_done) = (Arc::new(vec![index]), index, false, is_done);
            continue;
        }
        Arc::make_mut(&mut spot.items).push(index);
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
    for spot in &mut spots
    {
        // What is the most urgent here stands for the place.
        let front = map.model.markers.get(spot.front).map(Standing::of);
        spot.is_waiting = !spot.is_faded && matches!(front, Some(Standing::Later | Standing::InVain | Standing::Missed));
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

/// Put places that are closer than `reach` together: what is a crowd, and the few that
/// stay by themselves.
fn crowds(spots: Vec<Spot>, reach: f32, apart: impl Fn(Pos2, Pos2) -> f32) -> (Vec<Bubble>, Vec<Spot>)
{
    let mut bubbles: Vec<Bubble> = Vec::new();
    for spot in spots
    {
        match nearest_within(&mut bubbles, spot.at, reach, &apart)
        {
            Some(bubble) => bubble.add(spot),
            None => bubbles.push(Bubble { middle: spot.at, spots: Arc::new(vec![spot]) }),
        }
    }
    let (bubbles, few): (Vec<Bubble>, Vec<Bubble>) = bubbles.into_iter().partition(|bubble| return bubble.spots.len() >= LEAST_GROUP);
    return (bubbles, few.into_iter().flat_map(|bubble| return Arc::try_unwrap(bubble.spots).unwrap_or_else(|shared| return (*shared).clone())).collect());
}

fn nearest_within<'b>(bubbles: &'b mut [Bubble], at: Pos2, reach: f32, apart: impl Fn(Pos2, Pos2) -> f32) -> Option<&'b mut Bubble>
{
    let near = bubbles.iter_mut().map(|bubble| return (apart(bubble.middle, at), bubble));
    let nearest = near.filter(|(distance, _)| return *distance <= reach).min_by(|left, right| return left.0.total_cmp(&right.0));
    return nearest.map(|(_, bubble)| return bubble);
}

/// How large the selected mark is where the others have this radius.
fn chosen_radius(radius: f32) -> f32
{
    return radius.max(SMALLEST_MARKER) + 2.0;
}

/// Put places that are close to each other on a picture of `size` together. What
/// is done or hidden makes no crowd: it is small, and lies between the others. What has
/// to wait makes none of what can be done now, and wider ones of its own. The bubbles make
/// room for the marks that are `kept_free`, each with how far it reaches.
fn grouped(spots: Vec<Spot>, size: Vec2, kept_free: &[(Pos2, f32)]) -> (Vec<Spot>, Vec<Bubble>)
{
    let apart = |one: Pos2, other: Pos2| return vec2((one.x - other.x) * size.x, (one.y - other.y) * size.y).length();
    let (quiet, left): (Vec<Spot>, Vec<Spot>) = spots.into_iter().partition(|spot| return spot.is_faded || spot.is_done);
    let (waiting, open): (Vec<Spot>, Vec<Spot>) = left.into_iter().partition(|spot| return spot.is_waiting);
    let (mut bubbles, few) = crowds(open, GROUP_REACH, apart);
    let mut away = Vec::new();
    for spot in waiting
    {
        match nearest_within(&mut bubbles, spot.at, GROUP_REACH, apart)
        {
            Some(bubble) => Arc::make_mut(&mut bubble.spots).push(spot),
            None => away.push(spot),
        }
    }
    let (others, few_waiting) = crowds(away, WAITING_REACH, apart);
    bubbles.extend(others);
    let mut single: Vec<Spot> = few.into_iter().chain(few_waiting).chain(quiet).collect();
    // One that takes something in grows, and has to make room again. Each round leaves
    // fewer marks, so there is a last one.
    loop
    {
        let marks = (bubbles.len(), single.len());
        for bubble in &mut bubbles
        {
            for (mark, reach) in kept_free
            {
                bubble.middle = beside(bubble.middle, *mark, bubble_radius(bubble) + reach, size);
            }
        }
        bubbles = without_overlap(bubbles, apart);
        single = left_beside(&mut bubbles, single, apart);
        if marks == (bubbles.len(), single.len())
        {
            return (single, bubbles);
        }
    }
}

/// Give to each bubble the places that it would cover, which leave it where it is. The
/// others stay by themselves.
fn left_beside(bubbles: &mut [Bubble], places: Vec<Spot>, apart: impl Fn(Pos2, Pos2) -> f32) -> Vec<Spot>
{
    let mut single = Vec::new();
    for spot in places
    {
        let over = bubbles.iter_mut().filter(|_| return !spot.is_faded);
        match over.into_iter().find(|bubble| return apart(bubble.middle, spot.at) <= bubble_radius(bubble) + COVERED)
        {
            Some(bubble) => Arc::make_mut(&mut bubble.spots).push(spot),
            None => single.push(spot),
        }
    }
    return single;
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

/// The part of a bubble that its figure takes.
const FIGURE_SHARE: f32 = 0.6;

pub(super) fn bubble_radius(bubble: &Bubble) -> f32
{
    // cast: allow a map has far fewer places than an f32 counts exactly
    let open = bubble.spots.iter().filter(|spot| return !spot.is_done).count().max(1) as f32;
    let size = if bubble.is_waiting() { WAITING_SIZE } else { 1.0 };
    return (SMALLEST_BUBBLE + open.log2() * 1.8).min(LARGEST_BUBBLE) * size;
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
    if let Some(chain) = map.venue_by_id(category)
    {
        return look_of_places(map, chain);
    }
    let symbol = map.model.layout.symbols.get(category).map(String::as_str);
    let icon = map.icons.as_ref().and_then(|icons| return icons.of_category(category));
    return CategoryLook::new(map.category_index(category), symbol).with_icon(icon);
}

/// Where that number stands beside a marker: on its corner, and beside the corner of a small
/// one, of which it would cover all.
fn count_place(point: Pos2, radius: f32) -> Pos2
{
    let aside = (COUNT_ON_IT - radius).max(0.0);
    return pos2(point.x + radius * 0.8 + aside, point.y - radius * 0.8 - aside * 0.5);
}

/// The number of a mark of this size: a small one has a small number.
pub(super) fn draw_count_of(painter: &egui::Painter, (point, radius): (Pos2, f32), count: usize)
{
    let part = ((radius - 6.0) / (COUNT_ON_IT - 6.0)).clamp(0.0, 1.0);
    draw_plate(painter, count_place(point, radius), count, 0.82 + 0.18 * part);
}

/// How many items are missing at a place that has several: `×3`, as a figure alone would be
/// the number of a stop.
pub(super) fn draw_count(painter: &egui::Painter, point: Pos2, count: usize)
{
    draw_plate(painter, point, count, 1.0);
}

fn draw_plate(painter: &egui::Painter, point: Pos2, count: usize, scale: f32)
{
    let font = theme::strong_font(&painter.ctx().style(), theme::TINY_SIZE * scale);
    let galley = painter.layout_no_wrap(format!("\u{d7}{count}"), font, PLATE_TEXT);
    let side = COUNT_SIDE * scale;
    let plate = Rect::from_center_size(point, vec2((galley.size().x + 7.0 * scale).max(side), side));
    painter.rect(plate, side / 2.0, PLATE, Stroke::new(scale, PLATE_TEXT.gamma_multiply(0.85)), egui::StrokeKind::Inside);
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
        return Spot { at: pos2(x, y), front, items: Arc::new(vec![front]), missing: 1, is_faded: false, is_done: false, is_waiting: false, size: 1.0 };
    }

    #[test]
    fn the_number_of_a_place_leaves_its_icon_to_be_seen()
    {
        let point = pos2(100.0, 100.0);
        for radius in [6.0_f32, 7.5, 9.0, 11.0, 13.0, 16.0]
        {
            // As wide as a number of two figures is at the most.
            let scale = 0.82 + 0.18 * ((radius - 6.0) / (COUNT_ON_IT - 6.0)).clamp(0.0, 1.0);
            let number = Rect::from_center_size(count_place(point, radius), vec2(23.0, COUNT_SIDE) * scale);
            let icon = Rect::from_center_size(point, Vec2::splat(radius * 1.3));
            let hidden = number.intersect(icon);
            let share = hidden.width().max(0.0) * hidden.height().max(0.0) / icon.area();
            assert!(share < 0.25, "{radius}: {share}");
        }
    }

    #[test]
    fn a_shared_place_stands_for_the_category_that_is_brought_out()
    {
        let map = sample_map();
        let category = |index: usize| return map.model.markers.get(index).expect("a marker").category.as_str();
        let other = (1..map.model.markers.len()).find(|index| return category(*index) != category(0)).expect("a second category");
        let shared = Spot { items: Arc::new(vec![0, other]), ..spot(0, 0.5, 0.5) };
        let context = egui::Context::default();
        let brought_out = |pointed: Option<&str>| {
            let spotlight = Spotlight::follow(&context, (pointed, 1.0), [category(0), category(other)].into_iter());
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
    fn what_has_to_wait_goes_into_wide_bubbles_and_hides_nothing_that_can_be_done()
    {
        let waiting = |front: usize, x: f32, y: f32| return Spot { is_waiting: true, ..spot(front, x, y) };
        let fronts = |spots: &[Spot]| return spots.iter().map(|spot| return spot.front).collect::<Vec<_>>();
        let points = |points: f32| return points / PLACED.width();

        // Too far apart for a bubble of what can be done, and one of what cannot.
        let far = [0.0, 38.0, -38.0].map(|x| return 0.5 + points(x));
        let (single, bubbles) = grouped(far.iter().map(|x| return spot(1, *x, 0.5)).collect(), PLACED.size(), &[]);
        assert_eq!((single.len(), bubbles.len()), (3, 0));
        let (single, bubbles) = grouped(far.iter().map(|x| return waiting(1, *x, 0.5)).collect(), PLACED.size(), &[]);
        assert_eq!((single.len(), bubbles.len()), (0, 1));
        let [bubble] = bubbles.as_slice() else
        {
            panic!("one bubble, not {}", bubbles.len());
        };
        assert!(bubble.is_waiting());
        let awake = Bubble { middle: bubble.middle, spots: Arc::new(vec![spot(0, 0.5, 0.5), spot(1, 0.5, 0.5), spot(2, 0.5, 0.5)]) };
        assert!(!awake.is_waiting() && bubble_radius(bubble) < bubble_radius(&awake), "it is the smaller one");

        // One thing to do beside two that wait stays what it is.
        let beside = vec![waiting(0, 0.5, 0.5), spot(1, 0.5 + points(20.0), 0.5), waiting(2, 0.5 - points(20.0), 0.5)];
        let (single, bubbles) = grouped(beside, PLACED.size(), &[]);
        assert_eq!((fronts(&single), bubbles.len()), (vec![1, 0, 2], 0));

        // Beside a crowd of things to do it is counted with them, and the bubble stays awake.
        let crowd = vec![spot(0, 0.5, 0.5), spot(1, 0.5 + points(10.0), 0.5), spot(2, 0.5 - points(10.0), 0.5), waiting(3, 0.5, 0.5 + points(30.0))];
        let (single, bubbles) = grouped(crowd, PLACED.size(), &[]);
        assert_eq!(single.len(), 0);
        assert!(bubbles.iter().all(|bubble| return !bubble.is_waiting() && bubble.items().count() == 4));
    }

    #[test]
    fn a_bubble_makes_room_for_the_mark_of_the_player()
    {
        let crowd = vec![spot(0, 0.5, 0.5), spot(1, 0.52, 0.5), spot(2, 0.48, 0.5)];
        for player in [pos2(0.5, 0.5), pos2(0.51, 0.5), pos2(0.5, 0.46)]
        {
            let (_, bubbles) = grouped(crowd.clone(), PLACED.size(), &[(player, PLAYER_ROOM)]);
            let bubble = bubbles.first().expect("one bubble");
            let far = (bubble.middle - player).length() * PLACED.width();
            assert!(far + 0.01 >= bubble_radius(bubble) + PLAYER_ROOM, "{player:?}: {far}");
        }
    }

    /// A bubble that takes in what it covers grows, and has to make room again.
    #[test]
    fn grown_bubbles_cover_neither_the_player_nor_a_place_nor_each_other()
    {
        const PLACES: u16 = 200;
        let size = vec2(700.0, 700.0);
        let apart = |one: Pos2, other: Pos2| return vec2((one.x - other.x) * size.x, (one.y - other.y) * size.y).length();
        for round in 0_u8..40
        {
            // Places all over the picture, others each time. Of each three, two have to wait: a
            // bubble of these wakes, and is larger at once, when it takes in the third.
            let mut state = u32::from(round).wrapping_mul(7919).wrapping_add(1);
            let mut next = || {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                return f32::from(u16::try_from(state >> 16).unwrap_or(0)) / 65_536.0;
            };
            let scattered = (0_u16..PLACES).map(|index| {
                return Spot { is_waiting: index % 3 != 0, ..spot(usize::from(index), next(), next()) };
            });
            let player = pos2(0.5, 0.5);
            let (single, bubbles) = grouped(scattered.collect(), size, &[(player, PLAYER_ROOM)]);
            let count: usize = bubbles.iter().map(|bubble| return bubble.spots.len()).sum();
            assert_eq!(single.len() + count, usize::from(PLACES), "no place is lost");
            for (index, bubble) in bubbles.iter().enumerate()
            {
                let radius = bubble_radius(bubble);
                assert!(apart(bubble.middle, player) + 0.01 >= radius + PLAYER_ROOM, "{round}: a bubble lies on the player");
                assert!(single.iter().all(|spot| return apart(bubble.middle, spot.at) > radius), "{round}: a bubble covers a place");
                let others = bubbles.iter().skip(index + 1);
                assert!(others.into_iter().all(|other| return apart(bubble.middle, other.middle) >= radius + bubble_radius(other)), "{round}: two bubbles");
            }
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
    fn the_marks_of_one_view_are_kept_while_it_stays_and_a_hidden_kind_lays_them_out_again()
    {
        let context = egui::Context::default();
        let map = sample_map();
        let panel = MapPanelState::default();
        let first = Marks::cached(&context, &panel, &map, PLACED, 1.0);
        let again = Marks::cached(&context, &panel, &map, PLACED, 1.0);
        assert_eq!(again.spots.len(), first.spots.len());
        assert_eq!(again.radius.to_bits(), first.radius.to_bits());
        let moved = PLACED.translate(vec2(5.0, 0.0));
        assert_eq!(Marks::cached(&context, &panel, &map, moved, 1.0).placed, moved, "another place on the screen is laid out anew");
        let category = map.model.markers.first().map(|marker| return marker.category.clone());
        let mut filtered = MapPanelState::default();
        if let Some(category) = &category
        {
            filtered.hidden_categories.insert(category.clone());
        }
        let fewer = Marks::cached(&context, &filtered, &map, PLACED, 1.0);
        assert!(category.is_some() && fewer.spots.len() < first.spots.len(), "the hidden kind is gone");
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
    fn the_selected_marker_is_in_no_bubble_and_under_none()
    {
        let mut map = sample_map();
        let first = map.model.markers.first().expect("a marker").clone();
        let [x, y] = first.world.expect("it has a place");
        let crowd = (0_u8..5).map(|index| {
            let mut marker = first.clone();
            (marker.item_id, marker.state, marker.standing) = (format!("near {index}"), MarkerState::Missing, None);
            marker.world = Some([x + f64::from(index), y]);
            return marker;
        });
        map.model.markers = crowd.collect();
        let mut panel = MapPanelState::default();
        let marks = Marks::lay_out(&panel, &map, PLACED, 1.0);
        assert_eq!((marks.spots.len(), marks.bubbles.len()), (0, 1), "they are one crowd");
        panel.selected = map.model.markers.get(2).map(super::super::super::super::window::MarkerKey::of);
        let marks = Marks::lay_out(&panel, &map, PLACED, 1.0);
        assert_eq!(marks.spots.iter().map(|spot| return spot.front).collect::<Vec<_>>(), [2]);
        let (at, reach) = marks.chosen().expect("it is selected");
        let bubble = marks.bubbles.first().expect("the others are one still");
        assert!(marks.on_screen(bubble.middle).distance(at) >= reach + bubble_radius(bubble), "the bubble made room");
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
        let tags = spots.iter().find(|spot| return spot.items.as_slice() == [0, 1]).expect("both tags are at one place");
        assert_eq!(tags.missing, 1);
        let shares = shares_of(&map, &Bubble { middle: tags.at, spots: Arc::new(vec![tags.clone()]) });
        assert_eq!(shares.iter().map(|share| return (share.tally.left(), share.tally.total)).collect::<Vec<_>>(), [(1, 2)]);
    }

    #[test]
    fn a_mark_in_the_distance_is_smaller_and_what_rests_smaller_still()
    {
        let sizes = [0.5, 1.0, 2.0, 4.0].map(|away| return size_in_the_distance(away, false));
        assert!(sizes.is_sorted_by(|near, far| return near >= far) && sizes[0] > sizes[3], "{sizes:?}");
        assert!((sizes[1] - 1.0).abs() < 1e-6 && size_in_the_distance(2.0, true) < sizes[2]);
        assert!((size_in_the_distance(0.8, true) - size_in_the_distance(0.8, false)).abs() < 1e-6, "close by nothing steps back");
    }

    #[test]
    fn marks_for_another_camera_are_told_from_those_before()
    {
        let canvas = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 1000.0));
        let map = sample_map();
        let marks = || return Marks::lay_out(&MapPanelState::default(), &map, canvas, 1.0);
        assert_eq!(marks().drawn_as(), marks().drawn_as());
        let moved = |by: f32| return marks().seen_through(canvas, |at| return Some((pos2(at.x + by, at.y), 1.0))).drawn_as();
        assert!(moved(0.1) == moved(0.1) && moved(0.1) != moved(0.2), "an open ring closes when the camera moves");
    }

    #[test]
    fn an_empty_ring_in_the_distance_is_left_out()
    {
        let canvas = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 1000.0));
        let marks = |radius: f32| {
            let spots = vec![Spot::sample(pos2(0.5, 0.1), 0, true), Spot::sample(pos2(0.5, 0.9), 1, true), Spot::sample(pos2(0.1, 0.1), 2, false)];
            let map = sample_map();
            let marks = Marks { radius, spots, bubbles: Vec::new(), chosen: None, next: None, ..Marks::lay_out(&MapPanelState::default(), &map, canvas, 1.0) };
            // What lies further up is further away.
            let seen = marks.seen_through(canvas, |at| return Some((at, if at.y < 0.5 { 1.3 } else { 1.0 })));
            let mut fronts: Vec<usize> = seen.spots.iter().map(|spot| return spot.front).collect();
            fronts.sort_unstable();
            return fronts;
        };
        assert_eq!(marks(8.0), [1, 2], "from high up only what can be done is seen there");
        assert_eq!(marks(16.0), [0, 1, 2], "it is large enough to say what it is");
    }

    #[test]
    fn a_bubble_says_what_is_left_of_each_category()
    {
        let map = sample_map();
        let bubble = Bubble { middle: pos2(0.5, 0.5), spots: Arc::new(vec![spot(0, 0.5, 0.5), spot(1, 0.5, 0.5), spot(2, 0.5, 0.5)]) };
        let shares = shares_of(&map, &bubble);
        let told: Vec<(&str, usize, usize)> = shares.iter().map(|share| return (share.id.as_str(), share.tally.left(), share.tally.total)).collect();
        // As much is left of both, and this map has no checklist that orders them.
        assert_eq!(told, [("jumps", 1, 1), ("tags", 1, 2)]);
    }
}
