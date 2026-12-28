//! A route while the game runs. It leads on from where the player is and not from the
//! last stop, gets shorter as they go along it, and goes on to the next stop once they
//! were at one. Whether something was done there only a save can tell.

use std::sync::Arc;
use super::{MapRoute, PlaceBits};
use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::route::{OrderFigures, Travel, distance};

/// A smaller step than this changes nothing that could be seen.
const STEP: f64 = 1.0;

/// Whoever is farther from the way than this has left it, and needs another one.
const BESIDE: f64 = 25.0;

/// So near the player is at a stop, and from so far on they went on from it.
const AT_STOP: f64 = 30.0;
const LEFT_STOP: f64 = 60.0;

/// Where the player of the running game is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Guidance
{
    pub(super) place: Option<[f64; 2]>,
    /// The stop they were at.
    been_at: Option<PlaceBits>,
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
        let was_led = self.guidance.place.is_some();
        self.guidance.place = place;
        if let Some(place) = place
        {
            if self.has_been_at_stop(place)
            {
                self.step(model, true);
                return true;
            }
            if was_led && self.shorten_way(place)
            {
                return false;
            }
        }
        self.find_legs(&model.ways(self.travel));
        return false;
    }

    /// Whether the player was at the next stop and has gone on from there, and there is
    /// another stop to go to.
    fn has_been_at_stop(&mut self, place: [f64; 2]) -> bool
    {
        let Some(stop) = self.next_stop().map(|stop| return stop.world) else
        {
            return false;
        };
        let (away, stop) = (distance(place, stop), stop.map(f64::to_bits));
        if away <= AT_STOP
        {
            self.guidance.been_at = Some(stop);
        }
        let is_over = away >= LEFT_STOP && self.guidance.been_at == Some(stop) && self.can_step(true);
        if is_over
        {
            self.guidance.been_at = None;
        }
        return is_over;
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
        let marker = |item: &str, x: f64| -> MapMarker {
            let mut marker = model.markers.first().expect("the sample has markers").clone();
            (marker.item_id, marker.world, marker.state) = (item.to_string(), Some([x, 0.0]), MarkerState::Missing);
            return marker;
        };
        let markers = [marker("one", 100.0), marker("two", 200.0), marker("three", 300.0)];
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
}
