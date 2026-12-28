//! A route while the game runs. It leads on from where the player is and not from the
//! last stop, gets shorter as they go along it, and goes on to the next stop once they
//! were at one. Whether something was done there only a save can tell.

use std::collections::BTreeSet;
use std::sync::Arc;
use super::{Leg, MapRoute, PlaceBits};
use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::route::{OrderFigures, Travel, distance};

/// A smaller step than this changes nothing that could be seen.
const STEP: f64 = 1.0;

/// Whoever is farther from the way than this has left it, and needs another one.
const BESIDE: f64 = 25.0;

/// So near the player is at a stop, and from so far on they went on from it.
const AT_STOP: f64 = 30.0;
const LEFT_STOP: f64 = 60.0;

/// Nobody goes so far from one look to the next: another save was loaded, or the player
/// woke up at a hospital. That is not to go on from a stop.
const JUMP: f64 = 150.0;

/// After so much of the way it is looked for anew: the orders to choose from have
/// become longer or shorter by then, and so may the way itself.
const LOOK_ANEW: f64 = 250.0;

/// Where the player of the running game is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Guidance
{
    pub(super) place: Option<[f64; 2]>,
    /// The next stop when they were at it, and those close behind it.
    been_at: BTreeSet<PlaceBits>,
    /// Where they were when the way was looked for last.
    looked_at: Option<[f64; 2]>,
    /// The ways from the place, until they are at another one.
    pub(super) from_here: Vec<(PlaceBits, Arc<Leg>)>,
}

impl Guidance
{
    /// The user chose where to go on, whatever stop they were at before.
    pub(super) fn begin_anew(&mut self)
    {
        self.been_at.clear();
    }
}

impl MapRoute
{
    /// The player is at this place of the running game now, or no game runs any more.
    /// Returns whether the route went on to the next stop with that.
    pub(crate) fn lead_from(&mut self, model: &WorldMapModel, place: Option<[f64; 2]>) -> bool
    {
        let has_moved = match (self.guidance.place, place)
        {
            (Some(before), Some(now)) => distance(before, now) >= STEP,
            (before, now) => before.is_some() != now.is_some(),
        };
        if !has_moved
        {
            return false;
        }
        let before = std::mem::replace(&mut self.guidance.place, place);
        self.guidance.from_here.clear();
        if self.next_stop().is_none()
        {
            return false;
        }
        if before.zip(place).is_some_and(|(before, now)| return distance(before, now) >= JUMP)
        {
            self.guidance.been_at.clear();
        }
        let goes_on = place.is_some_and(|place| return self.go_on_from_stops(place));
        let is_on_way = !goes_on && before.is_some() && place.is_some_and(|place| {
            let is_near = self.guidance.looked_at.is_some_and(|looked_at| return distance(looked_at, place) < LOOK_ANEW);
            return is_near && self.shorten_way(place);
        });
        if !is_on_way
        {
            self.guidance.looked_at = place;
            self.find_legs(&model.ways(self.travel));
        }
        return goes_on;
    }

    /// Go on past every stop that the player was at and has left. The last one stays the
    /// next one. Returns whether there was one.
    fn go_on_from_stops(&mut self, place: [f64; 2]) -> bool
    {
        // Of stops that lie side by side the player is at the nearest. One that lies farther
        // on does not count yet: the way may only lead past it.
        let mut last = self.next_stop().map(|stop| return stop.world);
        let side_by_side = self.way_ahead().map(|(_, stop)| return stop.world).take_while(|world| {
            return last.replace(*world).is_some_and(|last| return distance(last, *world) < LEFT_STOP);
        });
        let near = side_by_side.map(|world| return (distance(place, world), world)).filter(|(away, _)| return *away <= AT_STOP);
        let at_now = near.min_by(|(one, _), (other, _)| return one.total_cmp(other)).map(|(_, world)| return world.map(f64::to_bits));
        self.guidance.been_at.extend(at_now);
        let mut goes_on = false;
        while let Some(world) = self.next_stop().map(|stop| return stop.world)
        {
            let stop = world.map(f64::to_bits);
            let is_gone = distance(place, world) >= LEFT_STOP || at_now.is_some_and(|at_now| return at_now != stop);
            let has_left = is_gone && self.guidance.been_at.contains(&stop);
            let Some(next) = self.neighbour(true).filter(|_| return has_left) else
            {
                break;
            };
            self.next = next;
            goes_on = true;
        }
        return goes_on;
    }

    /// Take what the player has behind them off the way to the next stop. Returns false
    /// when they left it. A way through the air always begins anew: it is straight.
    fn shorten_way(&mut self, place: [f64; 2]) -> bool
    {
        if self.travel == Travel::Air
        {
            return false;
        }
        let Some(left) = self.ahead.first().and_then(|leg| return leg.left_from(place, BESIDE)) else
        {
            return false;
        };
        if let Some(first) = self.ahead.first_mut()
        {
            *first = Arc::new(left);
        }
        let kinds: Vec<&str> = self.stops.iter().skip(self.next).filter(|stop| return stop.is_open()).map(super::RouteStop::kind).collect();
        let figures = OrderFigures::of(self.order, self.ahead.iter().map(Arc::as_ref), &kinds);
        for order in self.orders.iter_mut().filter(|order| return order.order == figures.order)
        {
            *order = figures.clone();
        }
        return true;
    }

    /// Whether the way begins where the player of a running game is.
    pub(crate) fn is_led(&self) -> bool
    {
        return self.guidance.place.is_some();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::StopOrder;
    use crate::capabilities::world_map::{MapMarker, MarkerState};
    use crate::window::sample_map;

    /// A route from the origin to three places in a row, a hundred apart.
    fn route(model: &WorldMapModel) -> MapRoute
    {
        return route_over(model, &[("one", 100.0), ("two", 200.0), ("three", 300.0)]);
    }

    /// A route from the origin to places so far to the right.
    fn route_over(model: &WorldMapModel, places: &[(&str, f64)]) -> MapRoute
    {
        let marker = |(item, x): &(&str, f64)| -> MapMarker {
            let mut marker = model.markers.first().expect("the sample has markers").clone();
            (marker.item_id, marker.world, marker.state) = ((*item).to_string(), Some([*x, 0.0]), MarkerState::Missing);
            return marker;
        };
        let markers: Vec<MapMarker> = places.iter().map(marker).collect();
        return MapRoute::plan(model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], markers.iter()).expect("there is a way");
    }

    #[test]
    fn the_way_begins_where_the_player_is()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        assert!(!route.is_led());
        assert!(!route.lead_from(&map.model, Some([40.0, 0.0])));
        assert_eq!((route.next_leg().map(|leg| return leg.length), route.left().0), (Some(60.0), 260.0));
        route.lead_from(&map.model, Some([100.0, 30.0]));
        assert_eq!(route.next_leg().map(|leg| return leg.length), Some(30.0), "beside the way it begins there as well");
        assert!(!route.lead_from(&map.model, None));
        assert_eq!((route.is_led(), route.left().0), (false, 300.0), "without the game it begins where it was planned");
    }

    #[test]
    fn it_goes_on_once_the_player_was_at_a_stop_and_left_it()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        assert!(!route.lead_from(&map.model, Some([30.0, 0.0])));
        assert!(!route.lead_from(&map.model, Some([95.0, 0.0])), "they are there");
        assert!(!route.lead_from(&map.model, Some([140.0, 0.0])), "and look around");
        assert!(route.lead_from(&map.model, Some([165.0, 0.0])));
        assert_eq!((route.next_index(), route.next_leg().map(|leg| return leg.length)), (1, Some(35.0)));
        // Whoever only drives by at a distance was not there.
        route.lead_from(&map.model, Some([200.0, 45.0]));
        assert!(!route.lead_from(&map.model, Some([270.0, 45.0])));
        assert_eq!(route.next_index(), 1);
    }

    #[test]
    fn the_last_stop_stays_the_next_one()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        assert!(route.go_to(&map.model, 2));
        for x in [290.0, 400.0]
        {
            assert!(!route.lead_from(&map.model, Some([x, 0.0])));
        }
        assert_eq!((route.next_index(), route.next_leg().map(|leg| return leg.length)), (2, Some(100.0)));
    }

    #[test]
    fn a_stop_that_the_user_goes_back_to_is_the_next_one_until_they_were_there()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        route.lead_from(&map.model, Some([95.0, 0.0]));
        route.step(&map.model, true);
        route.lead_from(&map.model, Some([170.0, 0.0]));
        route.step(&map.model, false);
        assert!(!route.lead_from(&map.model, Some([172.0, 0.0])));
        assert_eq!(route.next_index(), 0);
        route.lead_from(&map.model, Some([110.0, 0.0]));
        assert!(route.lead_from(&map.model, Some([165.0, 0.0])));
        assert_eq!(route.next_index(), 1);
    }

    fn two_side_by_side(model: &WorldMapModel) -> MapRoute
    {
        return route_over(model, &[("one", 100.0), ("beside", 120.0), ("three", 300.0)]);
    }

    #[test]
    fn stops_side_by_side_are_visited_one_after_the_other()
    {
        let map = sample_map();
        let mut route = two_side_by_side(&map.model);
        let mut next_at = |x: f64| {
            route.lead_from(&map.model, Some([x, 0.0]));
            return route.next_index();
        };
        assert_eq!([80.0, 105.0, 115.0, 165.0, 185.0].map(&mut next_at), [0, 0, 1, 1, 2]);
    }

    #[test]
    fn whoever_comes_to_the_second_of_two_stops_first_still_has_the_first_before_them()
    {
        let map = sample_map();
        let mut route = two_side_by_side(&map.model);
        let mut next_at = |x: f64| {
            route.lead_from(&map.model, Some([x, 0.0]));
            return route.next_index();
        };
        assert_eq!([140.0, 120.0, 185.0].map(&mut next_at), [0, 0, 0], "they were at the second alone");
        assert_eq!([120.0, 100.0, 35.0].map(&mut next_at), [0, 0, 2], "and then at both");
    }

    #[test]
    fn a_stop_farther_on_that_the_way_leads_past_is_still_to_come()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        route.lead_from(&map.model, Some([190.0, 0.0]));
        route.lead_from(&map.model, Some([95.0, 0.0]));
        assert!(route.lead_from(&map.model, Some([20.0, 0.0])));
        assert_eq!(route.next_index(), 1);
    }

    #[test]
    fn whoever_wakes_up_somewhere_else_has_not_gone_on_from_the_stop()
    {
        let map = sample_map();
        let mut route = route(&map.model);
        route.lead_from(&map.model, Some([95.0, 0.0]));
        assert!(!route.lead_from(&map.model, Some([900.0, 0.0])));
        assert!(!route.lead_from(&map.model, Some([905.0, 0.0])));
        assert_eq!(route.next_index(), 0);
    }
}
