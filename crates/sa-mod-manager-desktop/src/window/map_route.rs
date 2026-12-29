//! The route through what is still missing on the map: its stops, which one is
//! next, and how it shrinks as saves come in with items done.

use super::BTreeMap;
use super::map_panel::{MarkerKey, ShownMap};
use crate::capabilities::world_map::route::{Itinerary, OrderFigures, StopOrder, Travel, Ways, distance, length_and_time, open_stops};
use crate::capabilities::world_map::{MapMarker, WorldMapModel};
use crate::capabilities::world_map::roads::Leg;
use std::sync::Arc;
use self::guidance::Guidance;

pub(crate) use self::next_turn::{NextTurn, next_turn};
pub(crate) use self::ride::Ride;

mod guidance;
mod measured;
mod next_turn;
mod ride;

/// A place to go to, with everything there that the route is for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RouteStop
{
    pub(crate) world: [f64; 2],
    items: Vec<MarkerKey>,
    /// What of it is missing in the save that is shown.
    pub(crate) missing: Vec<MarkerKey>,
}

impl RouteStop
{
    /// There is still something to do here.
    pub(crate) fn is_open(&self) -> bool
    {
        return !self.missing.is_empty();
    }

    /// Whether the route is for one of these items here.
    pub(crate) fn holds(&self, is_asked: impl Fn(&MarkerKey) -> bool) -> bool
    {
        return self.items.iter().any(is_asked);
    }

    /// Add what another stop at the same place is for.
    fn join(&mut self, other: Self)
    {
        for (own, others) in [(&mut self.items, other.items), (&mut self.missing, other.missing)]
        {
            own.extend(others.into_iter().filter(|key| return !own.contains(key)).collect::<Vec<_>>());
        }
    }

    /// The category that is done here; the first, where there are several.
    fn kind(&self) -> &str
    {
        return self.items.first().map_or("", |key| return key.category.as_str());
    }

    /// What the stop is named after: what is missing here, or else what was.
    pub(crate) fn first_item(&self) -> Option<&MarkerKey>
    {
        return self.missing.first().or(self.items.first());
    }
}

/// Where a stop stands on the way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopStanding
{
    /// Nothing can be done here any more: it is done, or the story shut it.
    Finished,
    /// Something is left here, and the user went on without it.
    Passed,
    Next,
    Ahead,
}

/// A stop and the way to it.
pub(crate) struct StopOnWay<'r>
{
    pub(crate) stop: &'r RouteStop,
    pub(crate) standing: StopStanding,
    /// From the stop before; none for a stop the way does not lead to.
    pub(crate) leg: Option<&'r Leg>,
    /// How far and how long it is from here over every stop before this one.
    pub(crate) way: (f64, Option<f64>),
}

/// A place of the world as bits, for one that is only compared.
type PlaceBits = [u64; 2];

/// The ends of a leg.
type LegEnds = [PlaceBits; 2];

/// How long somebody wants to play, and what one thing takes them, all in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimeToPlay
{
    pub(crate) seconds: f64,
    /// With the way to it.
    pub(crate) each: f64,
}

/// However fast somebody is, every stop takes so many seconds beside the way.
const LEAST_AT_STOP: f64 = 15.0;

/// How long so many stops take, of which the way alone is `way` seconds.
fn time_for(stops: usize, way: Option<f64>, each: f64) -> f64
{
    // cast: allow a few hundred stops
    let stops = stops as f64;
    return (stops * each).max(way.unwrap_or(0.0) + stops * LEAST_AT_STOP);
}

/// The most of `all` things for which `fits` is true. More of them take longer, so half
/// of what is still open falls away with every question. The first one always fits.
fn most_that_fit(all: usize, fits: impl Fn(usize) -> bool) -> usize
{
    let (mut good, mut bad) = (all.min(1), None);
    loop
    {
        let next = match bad
        {
            Some(bad) => good.midpoint(bad),
            None => good.saturating_mul(2).min(all),
        };
        if next <= good
        {
            return good;
        }
        if fits(next)
        {
            good = next;
        }
        else
        {
            bad = Some(next);
        }
    }
}

/// The stops keep their numbers: one that is done stays in the list, so that
/// looking at an older save opens it again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MapRoute
{
    start: [f64; 2],
    travel: Travel,
    order: StopOrder,
    /// What is left in each order of the stops, where there is more than one
    /// category to put in order.
    orders: Vec<OrderFigures>,
    /// The places in each order, as they were put in it last.
    sequences: Vec<(StopOrder, Vec<PlaceBits>)>,
    stops: Vec<RouteStop>,
    /// The stops that lie where the player is not to go now.
    closed_off: Vec<RouteStop>,
    /// What needs more money or skill than the save has.
    beyond: Vec<RouteStop>,
    /// How many places were left out because the story takes back what is done there now.
    in_vain: usize,
    /// How long it may take, where somebody has only so much time.
    time: Option<TimeToPlay>,
    /// The stops for which that is too short.
    later: Vec<RouteStop>,
    next: usize,
    /// The way behind: from the start over every stop before the next one.
    behind: Vec<Arc<Leg>>,
    /// The way to each open stop from the next one on.
    ahead: Vec<Arc<Leg>>,
    /// Every leg found so far. Finding one takes a moment, and going back and
    /// forth asks for the same ones.
    found: BTreeMap<LegEnds, Arc<Leg>>,
    guidance: Guidance,
}

impl MapRoute
{
    /// A stop for every place of `markers` where something is missing.
    fn stops_of<'m>(markers: impl Iterator<Item = &'m MapMarker>) -> Vec<RouteStop>
    {
        let stops = open_stops(markers).into_iter().map(|stop| {
            let items: Vec<MarkerKey> = stop.markers.into_iter().map(MarkerKey::of).collect();
            return RouteStop { world: stop.world, missing: items.clone(), items };
        });
        return stops.collect();
    }

    /// The same route, which knows what it does not lead to: what is closed off,
    /// what needs more money or skill, and how much would be done in vain.
    pub(crate) fn without<'m>(
        mut self,
        closed: impl Iterator<Item = &'m MapMarker>,
        beyond: impl Iterator<Item = &'m MapMarker>,
        in_vain: usize,
    ) -> Self
    {
        (self.closed_off, self.beyond, self.in_vain) = (Self::stops_of(closed), Self::stops_of(beyond), in_vain);
        return self;
    }

    /// Says what the route does not lead to, if there is anything.
    pub(crate) fn leaves_out(&self) -> Option<String>
    {
        let closed = self.closed_off();
        let beyond: usize = self.beyond.iter().map(|stop| return stop.missing.len()).sum();
        let mut left = Vec::new();
        if closed > 0
        {
            left.push(format!("{closed} where the police hunts you now"));
        }
        if beyond > 0
        {
            left.push(format!("{beyond} that need more money or skill than you have"));
        }
        if self.in_vain > 0
        {
            left.push(format!("{} that the story takes back again", self.in_vain));
        }
        let last = left.pop()?;
        let told = if left.is_empty() { last } else { format!("{} and {last}", left.join(", ")) };
        return Some(format!("Planned without {told}."));
    }

    /// How many places the route does not lead to because they are closed off.
    pub(crate) fn closed_off(&self) -> usize
    {
        return self.closed_off.iter().filter(|stop| return stop.is_open()).count();
    }

    /// A route from `start` through the places of `markers` that are missing.
    /// `None` when there is none.
    pub(crate) fn plan<'m>(
        model: &WorldMapModel,
        (travel, order): (Travel, StopOrder),
        start: [f64; 2],
        markers: impl Iterator<Item = &'m MapMarker>,
    ) -> Option<Self>
    {
        return Self::plan_within(model, (travel, order), (start, None), markers);
    }

    /// The same through as many places around the start as there is time for.
    pub(crate) fn plan_within<'m>(
        model: &WorldMapModel,
        (travel, order): (Travel, StopOrder),
        (start, time): ([f64; 2], Option<TimeToPlay>),
        markers: impl Iterator<Item = &'m MapMarker>,
    ) -> Option<Self>
    {
        let stops = Self::stops_of(markers);
        if stops.is_empty()
        {
            return None;
        }
        let mut route = Self {
            start,
            travel,
            order,
            orders: Vec::new(),
            sequences: Vec::new(),
            stops: Vec::new(),
            closed_off: Vec::new(),
            beyond: Vec::new(),
            in_vain: 0,
            time,
            later: Vec::new(),
            next: 0,
            behind: Vec::new(),
            ahead: Vec::new(),
            found: BTreeMap::new(),
            guidance: Guidance::default(),
        };
        let ways = model.ways(travel);
        let stops = route.within_time(&ways, stops);
        route.put_in_order(&ways, &stops);
        route.find_legs(&ways);
        return Some(route);
    }

    /// It may take so long, or any time, when it is next put in order.
    pub(crate) fn take_time(&mut self, time: Option<TimeToPlay>)
    {
        self.time = time;
    }

    /// How many seconds all that is ahead takes somebody whom one thing takes `each`.
    pub(crate) fn time_ahead(&self, each: f64) -> f64
    {
        return time_for(self.way_ahead().count(), self.left().1, each);
    }

    /// Everything on it is done: what comes now is a stretch of its own, from where the
    /// player is, or else from the last stop. While something is left to do it goes on.
    pub(crate) fn begin_anew(&mut self, player: Option<[f64; 2]>)
    {
        if self.next_stop().is_some()
        {
            return;
        }
        self.start = player.or(self.stops.last().map(|stop| return stop.world)).unwrap_or(self.start);
        self.stops.clear();
        self.next = 0;
        self.guidance.begin_anew();
    }

    /// How many places are left for another time.
    pub(crate) fn later(&self) -> usize
    {
        return self.later.iter().filter(|stop| return stop.is_open()).count();
    }

    /// Of these stops those around here, as many as there is time for. The others are kept
    /// for later. One is taken in any case.
    fn within_time(&mut self, ways: &Ways<'_>, mut open: Vec<RouteStop>) -> Vec<RouteStop>
    {
        self.later.clear();
        let Some(time) = self.time else
        {
            return open;
        };
        let here = self.here();
        open.sort_by(|one, other| return distance(here, one.world).total_cmp(&distance(here, other.world)));
        let fits = |count: usize| {
            let places: Vec<([f64; 2], &str)> = open.iter().take(count).map(|stop| return (stop.world, stop.kind())).collect();
            let way = Itinerary::new(ways, here, &places).in_order(self.order);
            let mut from = here;
            let legs = way.into_iter().filter_map(|place| return places.get(place)).map(|(to, _)| return ways.leg(std::mem::replace(&mut from, *to), *to).seconds);
            return time_for(places.len(), legs.sum(), time.each) <= time.seconds;
        };
        self.later = open.split_off(most_that_fit(open.len(), fits));
        return open;
    }

    /// Go on in another way or another order from here: the stops that are left
    /// are put in the order that suits it. Places that are closed now leave the
    /// way, and those that are not any more come back to it.
    pub(crate) fn go_on_by(&mut self, model: &WorldMapModel, (travel, order): (Travel, StopOrder), is_closed: impl Fn([f64; 2]) -> bool)
    {
        if self.travel != travel
        {
            self.forget_ways();
        }
        (self.travel, self.order) = (travel, order);
        let ways = model.ways(travel);
        let mut rest = self.stops.split_off(self.next.min(self.stops.len()));
        rest.append(&mut self.closed_off);
        rest.append(&mut self.later);
        let (closed, free): (Vec<RouteStop>, Vec<RouteStop>) = rest.into_iter().partition(|stop| return is_closed(stop.world));
        let (open, done): (Vec<RouteStop>, Vec<RouteStop>) = free.into_iter().partition(RouteStop::is_open);
        self.closed_off = closed;
        let open = self.within_time(&ways, open);
        self.put_in_order(&ways, &open);
        self.stops.extend(done);
        self.go_to_an_open_stop();
        self.find_legs(&ways);
    }

    /// Put these stops behind the ones the route has, in its order, and keep
    /// what comes after what in the other one.
    fn put_in_order(&mut self, ways: &Ways<'_>, open: &[RouteStop])
    {
        let places: Vec<([f64; 2], &str)> = open.iter().map(|stop| return (stop.world, stop.kind())).collect();
        let itinerary = Itinerary::new(ways, self.here(), &places);
        let has_kinds = open.iter().zip(open.iter().skip(1)).any(|(one, other)| return one.kind() != other.kind());
        let stops_of = |way: Vec<usize>| return way.into_iter().filter_map(|place| return open.get(place)).collect::<Vec<_>>();
        self.sequences.clear();
        if !has_kinds
        {
            self.stops.extend(stops_of(itinerary.in_order(StopOrder::Mixed)).into_iter().cloned());
            return;
        }
        for (order, way) in itinerary.in_each_order()
        {
            let way = stops_of(way);
            self.sequences.push((order, way.iter().map(|stop| return stop.world.map(f64::to_bits)).collect()));
            if order == self.order
            {
                self.stops.extend(way.into_iter().cloned());
            }
        }
    }

    /// See how long what is left takes in each of the orders. The one that is
    /// not travelled leads through the same stops as it was found, so that a
    /// step does not have to look for a new one.
    fn compare_orders(&mut self, ways: &Ways<'_>)
    {
        let left: Vec<([f64; 2], String)> =
            self.way_ahead().map(|(_, stop)| return (stop.world, stop.kind().to_string())).collect();
        self.orders.clear();
        if left.iter().zip(left.iter().skip(1)).all(|((_, one), (_, other))| return one == other)
        {
            return;
        }
        let here = self.here();
        for (order, places) in self.sequences.clone()
        {
            let found = places.iter().filter_map(|place| return left.iter().find(|(world, _)| return world.map(f64::to_bits) == *place));
            // What the user went back to comes first.
            let earlier = left.iter().filter(|(world, _)| return !places.contains(&world.map(f64::to_bits)));
            let way: Vec<&([f64; 2], String)> = if order == self.order { left.iter().collect() } else { earlier.chain(found).collect() };
            let mut from = here;
            let legs: Vec<Arc<Leg>> =
                way.iter().map(|(world, _)| return self.leg(ways, std::mem::replace(&mut from, *world), *world)).collect();
            let kinds: Vec<&str> = way.iter().map(|(_, kind)| return kind.as_str()).collect();
            self.orders.push(OrderFigures::of(order, legs.iter().map(Arc::as_ref), &kinds));
        }
    }

    pub(crate) fn travel(&self) -> Travel
    {
        return self.travel;
    }

    pub(crate) fn order(&self) -> StopOrder
    {
        return self.order;
    }

    /// The orders to choose from with what is left in each; none when all of
    /// that is of one category.
    pub(crate) fn orders(&self) -> &[OrderFigures]
    {
        return &self.orders;
    }

    /// The way behind and the way ahead, a leg for every stop.
    pub(crate) fn behind(&self) -> &[Arc<Leg>]
    {
        return &self.behind;
    }

    pub(crate) fn ahead(&self) -> &[Arc<Leg>]
    {
        return &self.ahead;
    }

    /// The ways that were found lead no longer as they did.
    fn forget_ways(&mut self)
    {
        self.found.clear();
        self.guidance.from_here.clear();
    }

    /// The way from one place to another, found once. One from where the player is now
    /// is kept until they are somewhere else.
    fn leg(&mut self, ways: &Ways<'_>, from: [f64; 2], to: [f64; 2]) -> Arc<Leg>
    {
        if self.guidance.place.is_some_and(|place| return place.map(f64::to_bits) == from.map(f64::to_bits))
        {
            let end = to.map(f64::to_bits);
            if let Some((_, leg)) = self.guidance.from_here.iter().find(|(known, _)| return *known == end)
            {
                return Arc::clone(leg);
            }
            let leg = Arc::new(ways.leg(from, to));
            self.guidance.from_here.push((end, Arc::clone(&leg)));
            return leg;
        }
        let ends = [from.map(f64::to_bits), to.map(f64::to_bits)];
        return self.found.entry(ends).or_insert_with(|| return Arc::new(ways.leg(from, to))).clone();
    }

    /// Find the legs again after the stops changed, and how long they are.
    fn find_legs(&mut self, ways: &Ways<'_>)
    {
        let behind: Vec<[f64; 2]> = self.stops.iter().take(self.next).map(|stop| return stop.world).collect();
        let left = self.stops.iter().skip(self.next).filter(|stop| return stop.is_open());
        let ahead: Vec<[f64; 2]> = left.map(|stop| return stop.world).collect();
        let mut here = self.start;
        self.behind = behind.into_iter().map(|to| return self.leg(ways, std::mem::replace(&mut here, to), to)).collect();
        here = self.here();
        self.ahead = ahead.into_iter().map(|to| return self.leg(ways, std::mem::replace(&mut here, to), to)).collect();
        self.compare_orders(ways);
    }

    /// Every stop in its order, with the way that leads to it.
    pub(crate) fn on_the_way(&self) -> Vec<StopOnWay<'_>>
    {
        let mut ahead = self.ahead.iter().map(Arc::as_ref);
        let mut way = (0.0, Some(0.0));
        let mut listed = Vec::with_capacity(self.stops.len());
        for (index, stop) in self.stops.iter().enumerate()
        {
            let standing = match index.cmp(&self.next)
            {
                _ if !stop.is_open() => StopStanding::Finished,
                std::cmp::Ordering::Less => StopStanding::Passed,
                std::cmp::Ordering::Equal => StopStanding::Next,
                std::cmp::Ordering::Greater => StopStanding::Ahead,
            };
            let is_left = matches!(standing, StopStanding::Next | StopStanding::Ahead);
            let leg = if is_left { ahead.next() } else { None };
            if let Some(leg) = leg
            {
                way = (way.0 + leg.length, way.1.zip(leg.seconds).map(|(before, own)| return before + own));
            }
            listed.push(StopOnWay { stop, standing, leg, way });
        }
        return listed;
    }

    pub(crate) fn stops(&self) -> &[RouteStop]
    {
        return &self.stops;
    }

    /// The place of the next stop in `stops`.
    pub(crate) fn next_index(&self) -> usize
    {
        return self.next;
    }

    /// Where to go now; `None` when everything on the route is done.
    pub(crate) fn next_stop(&self) -> Option<&RouteStop>
    {
        return self.stops.get(self.next).filter(|stop| return stop.is_open());
    }

    /// The stops that are left, from the next one on.
    pub(crate) fn way_ahead(&self) -> impl Iterator<Item = (usize, &RouteStop)>
    {
        return self.stops.iter().enumerate().skip(self.next).filter(|(_, stop)| return stop.is_open());
    }

    /// Which of the legs ahead leads to a stop with one of these items.
    pub(crate) fn leg_to(&self, is_asked: impl Fn(&MarkerKey) -> bool) -> Option<usize>
    {
        let leg = self.way_ahead().position(|(_, stop)| return stop.holds(&is_asked));
        return leg.filter(|leg| return *leg < self.ahead.len());
    }

    /// Where the way to the next stop starts: where the player of a running game is, or
    /// else at the stop before it, whether that one is done or was passed by.
    pub(crate) fn here(&self) -> [f64; 2]
    {
        if let Some(place) = self.guidance.place
        {
            return place;
        }
        let before = self.next.checked_sub(1).and_then(|index| return self.stops.get(index));
        return before.map_or(self.start, |stop| return stop.world);
    }

    /// The way to the next stop.
    pub(crate) fn next_leg(&self) -> Option<&Leg>
    {
        return self.ahead.first().map(Arc::as_ref);
    }

    /// How far it is to the end, and how long it takes when speeds are known.
    pub(crate) fn left(&self) -> (f64, Option<f64>)
    {
        return length_and_time(self.ahead.iter().map(Arc::as_ref));
    }

    /// The open stop after the next one, or the one before it.
    fn neighbour(&self, forward: bool) -> Option<usize>
    {
        let mut open = self.stops.iter().enumerate().filter(|(_, stop)| return stop.is_open());
        let found = if forward
        {
            open.find(|(index, _)| return *index > self.next)
        }
        else
        {
            open.take_while(|(index, _)| return *index < self.next).last()
        };
        return found.map(|(index, _)| return index);
    }

    pub(crate) fn can_step(&self, forward: bool) -> bool
    {
        return self.neighbour(forward).is_some();
    }

    /// Go on to the stop after this one, or back to the one before.
    pub(crate) fn step(&mut self, model: &WorldMapModel, forward: bool)
    {
        self.next = self.neighbour(forward).unwrap_or(self.next);
        self.guidance.begin_anew();
        self.find_legs(&model.ways(self.travel));
    }

    /// Go on with this stop. Returns whether something is left to do there; if
    /// not, the next stop stays the one it was.
    pub(crate) fn go_to(&mut self, model: &WorldMapModel, index: usize) -> bool
    {
        if !self.stops.get(index).is_some_and(RouteStop::is_open)
        {
            return false;
        }
        self.next = index;
        self.guidance.begin_anew();
        self.find_legs(&model.ways(self.travel));
        return true;
    }

    /// Go to this place first, and on with the route from there: no stop is passed by
    /// for it. A stop the route has comes forward, and any other place becomes one.
    pub(crate) fn go_first_to(&mut self, model: &WorldMapModel, marker: &MapMarker)
    {
        let Some(mut stop) = Self::stops_of(std::iter::once(marker)).pop() else
        {
            return;
        };
        let is_there = |other: &RouteStop| return other.world.map(f64::to_bits) == stop.world.map(f64::to_bits);
        let known = self.stops.iter().position(is_there);
        let closed = self.closed_off.iter().position(is_there);
        let later = self.later.iter().position(is_there);
        if let Some(index) = known
        {
            stop.join(self.stops.remove(index));
            if index < self.next
            {
                self.next = self.next.saturating_sub(1);
            }
        }
        if let Some(index) = closed
        {
            stop.join(self.closed_off.remove(index));
        }
        if let Some(index) = later
        {
            stop.join(self.later.remove(index));
        }
        self.next = self.next.min(self.stops.len());
        self.stops.insert(self.next, stop);
        self.guidance.begin_anew();
        self.find_legs(&model.ways(self.travel));
    }

    /// Leave a stop out. The next one stays the next one, unless it is that.
    pub(crate) fn leave_out(&mut self, model: &WorldMapModel, index: usize)
    {
        if index < self.stops.len()
        {
            self.stops.remove(index);
        }
        if index < self.next
        {
            self.next = self.next.saturating_sub(1);
        }
        self.go_to_an_open_stop();
        self.find_legs(&model.ways(self.travel));
    }

    /// See what the save that is shown now has done, and return at how many
    /// stops nothing is missing any more. The next stop stays the next one
    /// unless it is done, or the story has shut it. A save of another episode
    /// has a map without the items of this route, and says nothing about them.
    /// What the user hid is passed by, and keeps its number.
    pub(crate) fn follow_save(&mut self, map: &ShownMap, is_hidden: impl Fn(&MapMarker) -> bool) -> usize
    {
        let marker_of = |key: &MarkerKey| return map.stop_marker(key);
        let still_missing = |stop: &RouteStop, before: &[MarkerKey]| -> Vec<MarkerKey> {
            let is_left = |marker: &MapMarker| return marker.is_open() && !marker.is_shut() && !is_hidden(marker);
            let is_missing = |key: &&MarkerKey| return marker_of(key).map_or_else(|| return before.contains(key), is_left);
            return stop.items.iter().filter(is_missing).cloned().collect();
        };
        for stop in self.beyond.iter_mut().chain(&mut self.later)
        {
            let before = std::mem::take(&mut stop.missing);
            stop.missing = still_missing(stop, &before);
        }
        let mut done = 0usize;
        for stop in self.stops.iter_mut().chain(&mut self.closed_off)
        {
            let before = std::mem::take(&mut stop.missing);
            stop.missing = still_missing(stop, &before);
            let is_left = stop.items.iter().filter_map(marker_of).any(MapMarker::is_open);
            if !before.is_empty() && !stop.is_open() && !is_left
            {
                done = done.saturating_add(1);
            }
        }
        self.go_to_an_open_stop();
        // The save may have opened an area that the way went around.
        self.forget_ways();
        self.find_legs(&map.model.ways(self.travel));
        return done;
    }

    /// The first open stop from the next one on, or else the last one before.
    fn go_to_an_open_stop(&mut self)
    {
        if self.next_stop().is_none()
        {
            self.next = self.neighbour(true).or_else(|| return self.neighbour(false)).unwrap_or(self.next);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::{MapRoute, StopOrder, StopStanding, TimeToPlay, Travel, most_that_fit};
    use crate::capabilities::world_map::{MapMarker, MarkerState};
    use crate::window::sample_map;

    fn marker(item: &str, x: f64, state: MarkerState) -> MapMarker
    {
        let map = sample_map();
        let mut marker = map.model.markers.first().expect("the sample has markers").clone();
        marker.item_id = item.to_string();
        marker.world = Some([x, 0.0]);
        marker.state = state;
        return marker;
    }

    fn is_near(length: f64, expected: f64) -> bool
    {
        return (length - expected).abs() < 1e-9;
    }

    fn first_items(route: &MapRoute) -> Vec<&str>
    {
        let open = route.stops().iter().filter_map(|stop| return stop.missing.first());
        return open.map(|key| return key.item.as_str()).collect();
    }

    #[test]
    fn a_route_visits_what_is_missing_and_forgets_what_a_save_has_done()
    {
        let mut markers = vec![
            marker("far", 30.0, MarkerState::Missing),
            marker("done", 5.0, MarkerState::Done),
            marker("near", 10.0, MarkerState::Missing),
            marker("near-too", 10.0, MarkerState::Missing),
            marker("middle", 20.0, MarkerState::Missing),
        ];
        let mut route = MapRoute::plan(&sample_map().model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        assert_eq!(first_items(&route), ["near", "middle", "far"]);
        assert_eq!(route.next_stop().map(|stop| return stop.missing.len()), Some(2), "one place is one stop");
        assert!(is_near(route.left().0, 30.0));

        // The first stop is done: the way goes on from there, not from the start.
        let mut map = sample_map();
        let older = markers.clone();
        for marker in &mut markers
        {
            if marker.item_id.starts_with("near")
            {
                marker.state = MarkerState::Done;
            }
        }
        map.model.markers = markers;
        assert_eq!(route.follow_save(&map, |_| return false), 1);
        assert_eq!(first_items(&route), ["middle", "far"]);
        assert_eq!(route.next_index(), 1, "the stops keep their numbers");
        assert!(is_near(route.next_leg().expect("a leg").length, 10.0));
        assert!(is_near(route.left().0, 20.0));
        assert_eq!((route.behind().len(), route.ahead().len()), (1, 2), "one leg for each stop");
        let leg_to = |item: &str| return route.leg_to(|key| return key.item == item);
        assert_eq!((leg_to("middle"), leg_to("far")), (Some(0), Some(1)));
        assert_eq!((leg_to("near"), leg_to("done")), (None, None), "no way leads to what is done or was never a stop");
        assert!(!route.can_step(false));

        // Everything is done in one save and not in another.
        let newest = std::mem::take(&mut map.model.markers);
        map.model.markers = newest.iter().cloned().map(|marker| return MapMarker { state: MarkerState::Done, ..marker }).collect();
        assert_eq!(route.follow_save(&map, |_| return false), 2);
        assert!(route.next_stop().is_none());
        map.model.markers = older;
        assert_eq!(route.follow_save(&map, |_| return false), 0);
        assert_eq!(first_items(&route), ["near", "middle", "far"]);
        assert!(route.next_stop().is_some());
    }

    #[test]
    fn a_stop_that_is_shut_or_on_another_map_is_not_told_as_done()
    {
        use crate::capabilities::progress::{Availability, Facts, ItemStanding, MissedBy};
        let markers = vec![marker("near", 10.0, MarkerState::Missing), marker("far", 20.0, MarkerState::Missing)];
        let mut route = MapRoute::plan(&sample_map().model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        let mut map = sample_map();
        map.model.markers = markers.iter().cloned().map(|marker| return MapMarker { item_id: format!("other-{}", marker.item_id), ..marker }).collect();
        assert_eq!(route.follow_save(&map, |_| return false), 0, "a save of another episode says nothing of these");
        assert_eq!(first_items(&route), ["near", "far"]);

        map.model.markers = markers;
        if let Some(near) = map.model.markers.first_mut()
        {
            near.standing = Some(ItemStanding {
                availability: Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) },
                facts: Facts::default(),
                name: "Near".to_string(),
                category: "Places".to_string(),
            });
        }
        assert_eq!(route.follow_save(&map, |_| return false), 0, "it ended, and nobody did it");
        assert_eq!(first_items(&route), ["far"]);
        assert_eq!(route.next_index(), 1);
    }

    #[test]
    fn steps_and_skips_stay_on_the_route()
    {
        let markers = [10.0, 20.0, 30.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let mut route = MapRoute::plan(&sample_map().model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        let model = sample_map().model;
        route.step(&model, false);
        assert_eq!(route.next_index(), 0);
        route.step(&model, true);
        route.leave_out(&model, route.next_index());
        assert_eq!(first_items(&route), ["at-10", "at-30"]);
        assert_eq!(route.next_index(), 1);
        route.step(&model, true);
        assert_eq!(route.next_index(), 1, "there is nothing after the last one");
        route.leave_out(&model, 1);
        assert_eq!(route.next_index(), 0);
        route.leave_out(&model, 0);
        assert!(route.next_stop().is_none() && route.stops().is_empty());
    }

    #[test]
    fn a_place_can_come_first_and_the_route_goes_on_from_there()
    {
        let markers = [10.0, 20.0, 30.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let model = sample_map().model;
        let mut route = MapRoute::plan(&model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        route.step(&model, true);
        route.go_first_to(&model, markers.get(2).expect("the third"));
        assert_eq!((first_items(&route), route.next_index()), (vec!["at-10", "at-30", "at-20"], 1), "a stop comes forward");
        assert!(is_near(route.left().0, 30.0), "over the third back to the second: {}", route.left().0);
        route.go_first_to(&model, &marker("at-15", 15.0, MarkerState::Missing));
        assert_eq!((first_items(&route), route.next_index()), (vec!["at-10", "at-15", "at-30", "at-20"], 1), "a new place is a stop");
        route.go_first_to(&model, markers.first().expect("the first"));
        assert_eq!((first_items(&route), route.next_index()), (vec!["at-10", "at-15", "at-30", "at-20"], 0), "back to one that was passed by");
        route.go_first_to(&model, &marker("beside", 10.0, MarkerState::Missing));
        assert_eq!(route.stops().len(), 4, "one stop for one place");
        assert_eq!(route.next_stop().map(|stop| return stop.missing.len()), Some(2));
        route.go_first_to(&model, &marker("done", 40.0, MarkerState::Done));
        assert_eq!(route.stops().len(), 4, "there is nothing to do there");
    }

    #[test]
    fn the_list_of_the_stops_says_where_each_one_stands_and_how_far_it_is()
    {
        let mut markers = [10.0, 20.0, 30.0, 40.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let mut map = sample_map();
        let mut route =
            MapRoute::plan(&map.model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        assert!(route.go_to(&map.model, 1));
        if let Some(third) = markers.get_mut(2)
        {
            third.state = MarkerState::Done;
        }
        map.model.markers = markers.to_vec();
        route.follow_save(&map, |_| return false);
        let standings: Vec<StopStanding> = route.on_the_way().iter().map(|stop| return stop.standing).collect();
        assert_eq!(standings, [StopStanding::Passed, StopStanding::Next, StopStanding::Finished, StopStanding::Ahead]);
        let ways: Vec<f64> = route.on_the_way().iter().map(|stop| return stop.way.0).collect();
        assert!(ways.iter().zip([0.0, 10.0, 10.0, 30.0]).all(|(way, expected)| return is_near(*way, expected)), "{ways:?}");
        assert!(!route.go_to(&map.model, 2) && route.next_index() == 1, "nothing is left to do there");
        route.leave_out(&map.model, 0);
        assert_eq!(route.next_index(), 0, "the next stop stays the next one");
        assert_eq!(first_items(&route), ["at-20", "at-40"]);
    }

    #[test]
    fn one_kind_at_a_time_is_told_apart_from_the_shortest_way()
    {
        let markers = [("a", 10.0), ("b", 11.0), ("a", 20.0), ("b", 21.0)].map(|(category, x)| {
            return MapMarker { category: category.to_string(), ..marker(&format!("{category}-{x}"), x, MarkerState::Missing) };
        });
        let model = sample_map().model;
        let start = [0.0, 0.0];
        let mut route = MapRoute::plan(&model, (Travel::Air, StopOrder::Mixed), start, markers.iter()).expect("something is missing");
        assert_eq!(first_items(&route), ["a-10", "b-11", "a-20", "b-21"]);
        let told: Vec<(StopOrder, usize)> = route.orders().iter().map(|figures| return (figures.order, figures.changes)).collect();
        assert_eq!(told, [(StopOrder::Mixed, 3), (StopOrder::KindByKind, 1)]);
        let lengths: Vec<f64> = route.orders().iter().map(|figures| return figures.length).collect();
        assert!(lengths.iter().zip([21.0, 31.0]).all(|(length, expected)| return is_near(*length, expected)), "{lengths:?}");
        route.go_on_by(&model, (Travel::Air, StopOrder::KindByKind), |_| return false);
        assert_eq!(first_items(&route), ["a-10", "a-20", "b-21", "b-11"]);
        assert!(is_near(route.left().0, 31.0));
        route.step(&model, true);
        let left: Vec<f64> = route.orders().iter().map(|figures| return figures.length).collect();
        assert!(left.iter().zip([11.0, 21.0]).all(|(length, expected)| return is_near(*length, expected)), "of what is left: {left:?}");
        route.go_to(&model, 2);
        assert!(route.orders().is_empty(), "only one category is left");
        let same = MapRoute::plan(&model, (Travel::Air, StopOrder::Mixed), start, markers.iter().step_by(2)).expect("something is missing");
        assert!(same.orders().is_empty(), "one category has no other order");
    }

    #[test]
    fn as_much_is_taken_as_fits()
    {
        for most in 1..=20
        {
            assert_eq!(most_that_fit(20, |count| return count <= most), most);
        }
        assert_eq!((most_that_fit(0, |_| return true), most_that_fit(3, |_| return false)), (0, 1), "the first one is always taken");
    }

    #[test]
    fn a_route_for_a_short_time_leads_around_here_and_the_next_one_goes_on()
    {
        let markers = [10.0, 20.0, 30.0, 40.0, 50.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let mut map = sample_map();
        // One unit in a second.
        map.model.layout.routes.air_speed = Some(1.0);
        let by = (Travel::Air, StopOrder::Mixed);
        // Somebody fast: the way counts, and a quarter of a minute at each stop.
        let time = |seconds: f64, each: f64| return Some(TimeToPlay { seconds, each });
        let mut route = MapRoute::plan_within(&map.model, by, ([0.0, 0.0], time(55.0, 1.0)), markers.iter()).expect("something is missing");
        assert_eq!((first_items(&route), route.later()), (vec!["at-10", "at-20"], 3));
        assert_eq!(route.left().1, Some(20.0));
        assert!((route.time_ahead(1.0) - 50.0).abs() < 0.01 && (route.time_ahead(60.0) - 120.0).abs() < 0.01);
        let slow = MapRoute::plan_within(&map.model, by, ([0.0, 0.0], time(400.0, 120.0)), markers.iter()).expect("something is missing");
        assert_eq!((slow.stops().len(), slow.later()), (3, 2), "whom one thing takes two minutes does three of them");
        // Both are done: the next stretch begins where that one ended.
        let mut markers = markers.to_vec();
        for done in markers.iter_mut().take(2)
        {
            done.state = MarkerState::Done;
        }
        map.model.markers.clone_from(&markers);
        assert_eq!(route.follow_save(&map, |_| return false), 2);
        assert!(route.next_stop().is_none() && route.later() == 3);
        route.begin_anew(None);
        route.go_on_by(&map.model, by, |_| return false);
        assert_eq!((first_items(&route), route.here(), route.later()), (vec!["at-30", "at-40"], [20.0, 0.0], 1));
        route.begin_anew(Some([90.0, 0.0]));
        assert_eq!(route.here(), [20.0, 0.0], "this stretch is not done yet");
        route.take_time(None);
        route.go_on_by(&map.model, by, |_| return false);
        assert_eq!((first_items(&route), route.later()), (vec!["at-30", "at-40", "at-50"], 0), "all that is left");
        let short = MapRoute::plan_within(&map.model, by, ([0.0, 0.0], time(1.0, 1.0)), markers.iter()).expect("something is missing");
        assert_eq!((first_items(&short), short.later()), (vec!["at-30"], 2), "one stop is taken in any case");
        let mut short = short;
        short.go_first_to(&map.model, markers.get(3).expect("the fourth"));
        assert_eq!((first_items(&short), short.later()), (vec!["at-40", "at-30"], 1), "one of the others can be asked for");
    }

    #[test]
    fn what_is_closed_off_leaves_the_way_and_comes_back_to_it()
    {
        let markers = [10.0, 20.0, 30.0, 40.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let model = sample_map().model;
        let (closed, open): (Vec<&MapMarker>, Vec<&MapMarker>) = markers.iter().partition(|marker| return marker.item_id == "at-40");
        let by = (Travel::Air, StopOrder::Mixed);
        let route = MapRoute::plan(&model, by, [0.0, 0.0], open.into_iter()).expect("something is missing");
        let mut route = route.without(closed.into_iter(), std::iter::empty(), 0);
        route.leave_out(&model, 1);
        assert_eq!((first_items(&route), route.closed_off()), (vec!["at-10", "at-30"], 1));
        route.go_on_by(&model, by, |_| return false);
        assert_eq!(first_items(&route), ["at-10", "at-30", "at-40"], "what was left out stays out");
        assert_eq!(route.closed_off(), 0);
        route.go_on_by(&model, by, |[x, _]| return x > 25.0);
        assert_eq!((first_items(&route), route.closed_off()), (vec!["at-10"], 2));
        assert_eq!(route.leaves_out().as_deref(), Some("Planned without 2 where the police hunts you now."));
        let dear = marker("at-50", 50.0, MarkerState::Missing);
        let route_and_dear = MapRoute::plan(&model, by, [0.0, 0.0], markers.iter().take(1)).expect("something is missing");
        let mut route_and_dear = route_and_dear.without(markers.iter().skip(3), std::iter::once(&dear), 2);
        let all = "Planned without 1 where the police hunts you now, 1 that need more money or skill than you have and 2 that the story takes back again.";
        assert_eq!(route_and_dear.leaves_out().as_deref(), Some(all));
        route_and_dear.go_on_by(&model, by, |_| return false);
        assert_eq!(route_and_dear.leaves_out().as_deref(), Some("Planned without 1 that need more money or skill than you have and 2 that the story takes back again."));
        route.go_on_by(&model, by, |_| return true);
        assert!(route.next_stop().is_none() && route.closed_off() == 3);
        route.go_on_by(&model, by, |_| return false);
        assert_eq!(first_items(&route), ["at-10", "at-30", "at-40"]);
    }

    #[test]
    fn what_the_user_hides_is_passed_by_and_keeps_its_place()
    {
        let markers = [10.0, 20.0, 30.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let mut map = sample_map();
        let mut route =
            MapRoute::plan(&map.model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        map.model.markers = markers.to_vec();
        assert_eq!(route.follow_save(&map, |marker| return marker.item_id == "at-10"), 0, "hidden is not done");
        assert_eq!((first_items(&route), route.next_index()), (vec!["at-20", "at-30"], 1));
        route.follow_save(&map, |_| return false);
        assert_eq!((first_items(&route), route.next_index()), (vec!["at-10", "at-20", "at-30"], 1));
    }

    #[test]
    fn another_way_to_travel_puts_only_the_stops_that_are_left_in_order_again()
    {
        let markers = [10.0, 20.0, 30.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let model = sample_map().model;
        let mut route = MapRoute::plan(&model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("something is missing");
        route.step(&model, true);
        route.go_on_by(&model, (Travel::default(), StopOrder::Mixed), |_| return false);
        assert_eq!(first_items(&route), ["at-10", "at-20", "at-30"]);
        assert_eq!((route.next_index(), route.travel()), (1, Travel::default()));
        assert!(is_near(route.left().0, 20.0));
    }

    #[test]
    fn there_is_no_route_through_nothing()
    {
        let done = [marker("done", 5.0, MarkerState::Done)];
        assert_eq!(MapRoute::plan(&sample_map().model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], done.iter()), None);
    }
}
