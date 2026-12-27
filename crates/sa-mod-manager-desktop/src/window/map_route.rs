//! The route through what is still missing on the map: its stops, which one is
//! next, and how it shrinks as saves come in with items done.

use super::map_panel::{MarkerKey, ShownMap};
use crate::capabilities::world_map::route::{distance, stops_through, way_length};
use crate::capabilities::world_map::MapMarker;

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
}

/// The stops keep their numbers: one that is done stays in the list, so that
/// looking at an older save opens it again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MapRoute
{
    pub(crate) start: [f64; 2],
    stops: Vec<RouteStop>,
    next: usize,
}

impl MapRoute
{
    /// A route from `start` through the places of `markers` that are missing.
    /// `None` when there is none.
    pub(crate) fn plan<'m>(start: [f64; 2], markers: impl Iterator<Item = &'m MapMarker>) -> Option<Self>
    {
        let stops: Vec<RouteStop> = stops_through(start, markers)
            .into_iter()
            .map(|stop| {
                let items: Vec<MarkerKey> = stop.markers.into_iter().map(MarkerKey::of).collect();
                return RouteStop { world: stop.world, missing: items.clone(), items };
            })
            .collect();
        return (!stops.is_empty()).then_some(Self { start, stops, next: 0 });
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

    /// Where the way to the next stop starts: at the stop before it, whether
    /// that one is done or was passed by.
    pub(crate) fn here(&self) -> [f64; 2]
    {
        let before = self.next.checked_sub(1).and_then(|index| return self.stops.get(index));
        return before.map_or(self.start, |stop| return stop.world);
    }

    /// How far the next stop is.
    pub(crate) fn next_leg(&self) -> f64
    {
        return self.next_stop().map_or(0.0, |stop| return distance(self.here(), stop.world));
    }

    /// How far it is to the end.
    pub(crate) fn length_left(&self) -> f64
    {
        return way_length(self.here(), self.way_ahead().map(|(_, stop)| return stop.world));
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
    pub(crate) fn step(&mut self, forward: bool)
    {
        self.next = self.neighbour(forward).unwrap_or(self.next);
    }

    /// Leave the next stop out.
    pub(crate) fn skip(&mut self)
    {
        if self.next < self.stops.len()
        {
            self.stops.remove(self.next);
        }
        self.go_to_an_open_stop();
    }

    /// See what the save that is shown now has done, and return at how many
    /// stops nothing is missing any more. The next stop stays the next one
    /// unless it is done, or the story has shut it. A save of another episode
    /// has a map without the items of this route, and says nothing about them.
    pub(crate) fn follow_save(&mut self, map: &ShownMap) -> usize
    {
        let marker_of = |key: &MarkerKey| return map.model.markers.iter().find(|marker| return key.is(marker));
        let mut done = 0usize;
        for stop in &mut self.stops
        {
            let before = std::mem::take(&mut stop.missing);
            let is_missing = |key: &&MarkerKey| {
                return marker_of(key).map_or_else(|| return before.contains(key), |marker| return marker.is_open() && !marker.is_shut());
            };
            stop.missing = stop.items.iter().filter(is_missing).cloned().collect();
            let is_left = stop.items.iter().filter_map(marker_of).any(MapMarker::is_open);
            if !before.is_empty() && !stop.is_open() && !is_left
            {
                done = done.saturating_add(1);
            }
        }
        self.go_to_an_open_stop();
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
    use super::MapRoute;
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
        let mut route = MapRoute::plan([0.0, 0.0], markers.iter()).expect("something is missing");
        assert_eq!(first_items(&route), ["near", "middle", "far"]);
        assert_eq!(route.next_stop().map(|stop| return stop.missing.len()), Some(2), "one place is one stop");
        assert!(is_near(route.length_left(), 30.0));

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
        assert_eq!(route.follow_save(&map), 1);
        assert_eq!(first_items(&route), ["middle", "far"]);
        assert_eq!(route.next_index(), 1, "the stops keep their numbers");
        assert!(is_near(route.next_leg(), 10.0));
        assert!(is_near(route.length_left(), 20.0));
        assert!(!route.can_step(false));

        // Everything is done in one save and not in another.
        let newest = std::mem::take(&mut map.model.markers);
        map.model.markers = newest.iter().cloned().map(|marker| return MapMarker { state: MarkerState::Done, ..marker }).collect();
        assert_eq!(route.follow_save(&map), 2);
        assert!(route.next_stop().is_none());
        map.model.markers = older;
        assert_eq!(route.follow_save(&map), 0);
        assert_eq!(first_items(&route), ["near", "middle", "far"]);
        assert!(route.next_stop().is_some());
    }

    #[test]
    fn a_stop_that_is_shut_or_on_another_map_is_not_told_as_done()
    {
        use crate::capabilities::progress::{Availability, ItemStanding, MissedBy};
        let markers = vec![marker("near", 10.0, MarkerState::Missing), marker("far", 20.0, MarkerState::Missing)];
        let mut route = MapRoute::plan([0.0, 0.0], markers.iter()).expect("something is missing");
        let mut map = sample_map();
        map.model.markers = markers.iter().cloned().map(|marker| return MapMarker { item_id: format!("other-{}", marker.item_id), ..marker }).collect();
        assert_eq!(route.follow_save(&map), 0, "a save of another episode says nothing of these");
        assert_eq!(first_items(&route), ["near", "far"]);

        map.model.markers = markers;
        if let Some(near) = map.model.markers.first_mut()
        {
            near.standing = Some(ItemStanding {
                availability: Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) },
                note: None,
                name: "Near".to_string(),
                category: "Places".to_string(),
            });
        }
        assert_eq!(route.follow_save(&map), 0, "it ended, and nobody did it");
        assert_eq!(first_items(&route), ["far"]);
        assert_eq!(route.next_index(), 1);
    }

    #[test]
    fn steps_and_skips_stay_on_the_route()
    {
        let markers = [10.0, 20.0, 30.0].map(|x| return marker(&format!("at-{x}"), x, MarkerState::Missing));
        let mut route = MapRoute::plan([0.0, 0.0], markers.iter()).expect("something is missing");
        route.step(false);
        assert_eq!(route.next_index(), 0);
        route.step(true);
        route.skip();
        assert_eq!(first_items(&route), ["at-10", "at-30"]);
        assert_eq!(route.next_index(), 1);
        route.step(true);
        assert_eq!(route.next_index(), 1, "there is nothing after the last one");
        route.skip();
        assert_eq!(route.next_index(), 0);
        route.skip();
        assert!(route.next_stop().is_none() && route.stops().is_empty());
    }

    #[test]
    fn there_is_no_route_through_nothing()
    {
        let done = [marker("done", 5.0, MarkerState::Done)];
        assert_eq!(MapRoute::plan([0.0, 0.0], done.iter()), None);
    }
}
