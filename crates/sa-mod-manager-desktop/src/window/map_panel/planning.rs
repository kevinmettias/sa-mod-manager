//! Planning a route. A short one is there at once. To find a short way through hundreds of
//! places takes as long as a few dozen frames, so that is done beside the window.

use eframe::egui;
use super::{MapPanelState, MarkerKey, ShownMap, is_closed_at};
use super::super::map_route::{MapRoute, TimeToPlay};
use super::super::panel_load::PanelLoad;
use crate::capabilities::world_map::{MapMarker, WorldMapModel};
use crate::capabilities::world_map::route::{RouteChoice, StopOrder, Travel};
use std::sync::Arc;

/// A route through no more places than this is planned within a frame.
const PLANNED_AT_ONCE: usize = 60;

/// How many seconds one thing takes with the way to it while nothing is known of the
/// player, and what a pace is at the least and the most: one long mission is none.
const USUAL_PACE: f64 = 120.0;
const FASTEST_PACE: f64 = 20.0;
const SLOWEST_PACE: f64 = 900.0;

/// What a route is to lead through, and how.
pub(super) struct RouteWish
{
    start: [f64; 2],
    by: (Travel, StopOrder),
    /// How long it may take, where there is only so much time.
    time: Option<TimeToPlay>,
    open: Vec<MapMarker>,
    /// What lies where the player is hunted, and what lies beyond the picture.
    closed: Vec<MapMarker>,
    beyond: Vec<MapMarker>,
    in_vain: usize,
}

impl RouteWish
{
    fn plan(&self, model: &WorldMapModel) -> Option<MapRoute>
    {
        let route = MapRoute::plan_within(model, self.by, (self.start, self.time), self.open.iter())?;
        return Some(route.without(self.closed.iter(), self.beyond.iter(), self.in_vain));
    }
}

/// What came of it.
enum Planned
{
    /// A new route, and how many places were closed.
    Route(Option<MapRoute>, usize),
    /// The same one travelled otherwise.
    Again(MapRoute),
}

/// The planning that goes on beside the window.
#[derive(Default)]
pub(super) struct RoutePlanning
{
    load: PanelLoad<Planned>,
    /// The map that it is about. With another one the places are other ones too.
    map: Option<Arc<ShownMap>>,
    /// What was asked for, to ask it of another map.
    asked: Option<([f64; 2], Option<Vec<MarkerKey>>)>,
    /// The route is to be travelled another way as soon as there is a frame for it.
    is_travel_wanted: bool,
    /// The last one is done, and this one is the next stretch.
    begins_anew: bool,
}

impl MapPanelState
{
    /// Whether a route is being planned beside the window.
    pub(crate) fn is_planning(&self) -> bool
    {
        return self.planning.load.is_running() || self.planning.is_travel_wanted;
    }

    /// Take in a route that is planned, and plan what waits for it. The map calls this
    /// with every frame.
    pub(super) fn follow_planning(&mut self, context: &egui::Context)
    {
        if let Some(result) = self.planning.load.take_finished()
        {
            let is_same_map = match (&self.map, &self.planning.map)
            {
                (Some(shown), Some(asked)) => Arc::ptr_eq(shown, asked),
                _ => false,
            };
            let asked = self.planning.asked.take();
            match (result, self.map.clone(), asked)
            {
                (Ok(planned), Some(map), _) if is_same_map => self.take_planned(&map, planned),
                // Another save was read meanwhile, in which other things are left.
                (Ok(_), Some(_), Some((start, places))) => (self.route_wanted, self.route_start, self.route_through) = (true, Some(start), places),
                _ => {}
            }
        }
        self.plan_wanted_route(Some(context));
        if !self.planning.is_travel_wanted || self.planning.load.is_running()
        {
            return;
        }
        self.planning.is_travel_wanted = false;
        if let Some((mut route, map)) = self.route.clone().zip(self.map.clone())
        {
            let (by, goes_anywhere) = ((self.travel, self.order), self.through_closed);
            route.take_time(self.route_time());
            if std::mem::take(&mut self.planning.begins_anew)
            {
                route.begin_anew(map.model.players.first().map(|player| return player.world));
            }
            self.plan_beside(context, &map.clone(), move || {
                route.go_on_by(&map.model, by, |world| return !goes_anywhere && is_closed_at(&map, world));
                return Planned::Again(route);
            });
        }
    }

    fn plan_beside(&mut self, context: &egui::Context, map: &Arc<ShownMap>, plan: impl FnOnce() -> Planned + Send + 'static)
    {
        self.planning.map = Some(map.clone());
        self.planning.load.forget();
        self.planning.load.start_if_behind(context, 0, move || return Ok(plan()));
    }

    /// Plan the route that was asked for. The save being read may have other things
    /// left, and another place to start from. A long route waits for the frame's `context`.
    pub(super) fn plan_wanted_route(&mut self, context: Option<&egui::Context>)
    {
        let is_settled = self.route_wanted && !self.load.is_running() && !self.planning.load.is_running();
        let Some(map) = self.map.clone().filter(|_| return is_settled) else
        {
            return;
        };
        let Some(start) = self.route_start.or(map.model.players.first().map(|player| return player.world)) else
        {
            (self.route_wanted, self.start_asked) = (false, map.can_place_markers());
            return;
        };
        if let Some(categories) = self.shopping_wanted.take()
        {
            let shops = self.shopping_places(&map, start, &categories);
            if shops.is_empty()
            {
                (self.route_wanted, self.route_start) = (false, None);
                self.notice = Some("Nothing that is left can be bought at this point of the story.".to_string());
                return;
            }
            self.route_through = Some(shops);
        }
        let wish = self.route_wish(&map, start);
        // To see what fits into a time, many ways are looked for.
        if wish.open.len() > PLANNED_AT_ONCE || wish.time.is_some()
        {
            let Some(context) = context else
            {
                return;
            };
            let places = self.route_through.take();
            (self.route_wanted, self.route_start) = (false, None);
            self.planning.asked = Some((start, places));
            let model = map.clone();
            self.plan_beside(context, &map, move || return Planned::Route(wish.plan(&model.model), wish.closed.len()));
            return;
        }
        (self.route_wanted, self.route_start) = (false, None);
        self.plan_route(&map, start);
    }

    /// Everything that is shown and missing, or the places that were asked for.
    fn route_wish(&self, map: &ShownMap, start: [f64; 2]) -> RouteWish
    {
        let is_closed = |marker: &MapMarker| return !self.through_closed && self.is_in_closed_area(map, marker);
        let is_wanted = |marker: &MapMarker| return match &self.route_through
        {
            Some(places) => places.contains(&MarkerKey::of(marker)),
            None => self.shows(map, marker),
        };
        // Only a route that asks for shops leads to them.
        let shops = map.shop_stops.iter().filter(|_| return self.route_through.is_some());
        let markers = map.model.markers.iter().chain(shops);
        let shown = markers.filter(|marker| return is_wanted(marker) && self.pins.hiding(marker).is_none());
        let choice = RouteChoice::among(shown, is_closed);
        let own = |markers: Vec<&MapMarker>| return markers.into_iter().cloned().collect::<Vec<_>>();
        return RouteWish {
            start,
            by: (self.travel, self.order),
            time: self.route_time(),
            in_vain: choice.in_vain.len(),
            open: own(choice.open),
            closed: own(choice.closed),
            beyond: own(choice.beyond),
        };
    }

    /// Plan the way from `start` through every marker that is shown and
    /// missing, or through the places that were asked for, and go to its first stop.
    pub(crate) fn plan_route(&mut self, map: &ShownMap, start: [f64; 2])
    {
        let wish = self.route_wish(map, start);
        self.route_through = None;
        self.take_planned(map, Planned::Route(wish.plan(&map.model), wish.closed.len()));
    }

    fn take_planned(&mut self, map: &ShownMap, planned: Planned)
    {
        match planned
        {
            Planned::Again(route) =>
            {
                self.notice = route.leaves_out();
                self.route = Some(route);
                self.look_at_stop(map);
            }
            Planned::Route(route, left) =>
            {
                self.route = route;
                self.listing = super::MapListing::Stops;
                self.look_at_stop(map);
                self.notice = match (&self.route, left)
                {
                    (Some(route), _) => route.leaves_out(),
                    (None, 0) => Some("None of the shown markers is missing and can be done now.".to_string()),
                    (None, left) => Some(format!("All {left} that are missing lie where the police hunts you now. \u{201c}Routes into closed areas\u{201d} under the eye goes there all the same.")),
                };
            }
        }
    }

    /// How long a route may take.
    fn route_time(&self) -> Option<TimeToPlay>
    {
        return self.route_minutes.map(|minutes| return TimeToPlay { seconds: f64::from(minutes) * 60.0, each: self.seconds_for_one() });
    }

    /// What one thing takes the player, or takes most people while nobody knows that.
    pub(crate) fn seconds_for_one(&self) -> f64
    {
        return self.pace.unwrap_or(USUAL_PACE).clamp(FASTEST_PACE, SLOWEST_PACE);
    }

    /// How many seconds one thing takes the player, now that the saves tell it. A route for
    /// some minutes that was planned without that is planned once more.
    pub(crate) fn take_pace(&mut self, pace: Option<f64>)
    {
        let is_news = self.pace.is_none() && pace.is_some();
        self.pace = pace;
        if !is_news || self.route_minutes.is_none() || self.route.is_none()
        {
            return;
        }
        if let Some(map) = self.map.clone()
        {
            self.take_time(&map, self.route_minutes);
        }
    }

    /// Lead the route through as much as fits into so many minutes, or through all of it.
    /// With the time it has already it goes on from here.
    pub(crate) fn take_time(&mut self, map: &ShownMap, minutes: Option<u16>)
    {
        self.route_minutes = minutes;
        self.planning.begins_anew = self.route.as_ref().is_some_and(|route| return route.next_stop().is_none());
        self.travel_by(map, self.travel, self.order);
    }

    /// Travel routes this way and in this order from now on, the one that is
    /// planned as well, and go to its next stop.
    pub(crate) fn travel_by(&mut self, map: &ShownMap, travel: Travel, order: StopOrder)
    {
        (self.travel, self.order) = (travel, order);
        let goes_anywhere = self.through_closed;
        let Some(route) = &mut self.route else
        {
            return;
        };
        if route.way_ahead().count() > PLANNED_AT_ONCE || self.route_minutes.is_some() || route.later() > 0
        {
            self.planning.is_travel_wanted = true;
            return;
        }
        route.go_on_by(&map.model, (travel, order), |world| return !goes_anywhere && is_closed_at(map, world));
        self.look_at_stop(map);
        self.notice = self.route.as_ref().and_then(MapRoute::leaves_out);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::tests::sample_map;
    use crate::capabilities::world_map::{MarkerState, PlayerPlace};
    use std::time::{Duration, Instant};

    /// The player at `start`, and so many things that are missing in a long row.
    fn map_with(count: usize, start: [f64; 2]) -> ShownMap
    {
        let mut map = sample_map();
        let first = map.model.markers.iter().find(|marker| return marker.state == MarkerState::Missing && marker.world.is_some()).expect("something is missing").clone();
        let numbers = 0..u32::try_from(count).expect("a few hundred");
        map.model.markers = numbers.map(|number| return MapMarker { item_id: format!("tag-{number}"), world: Some([f64::from(number), 0.0]), ..first.clone() }).collect();
        map.model.players = vec![PlayerPlace { name: None, world: start, area: None, is_start: false, is_home: false, is_played: true, is_live: false }];
        return map;
    }

    fn plan_to_the_end(panel: &mut MapPanelState, context: &egui::Context)
    {
        let started = Instant::now();
        panel.follow_planning(context);
        while panel.is_planning() || panel.route_wanted
        {
            assert!(started.elapsed() < Duration::from_secs(60), "it never ended");
            std::thread::sleep(Duration::from_millis(2));
            panel.follow_planning(context);
        }
    }

    #[test]
    fn a_long_route_is_planned_beside_the_window_and_a_short_one_at_once()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        panel.show(Ok(map_with(PLANNED_AT_ONCE, [0.0, 0.0])));
        panel.want_route(None);
        assert!(panel.route.is_some(), "a short one is there with the click");

        (panel.route, panel.map) = (None, None);
        panel.show(Ok(map_with(100, [0.0, 0.0])));
        panel.want_route(None);
        assert!(panel.route.is_none() && panel.route_wanted, "it waits for a frame");
        plan_to_the_end(&mut panel, &context);
        let stops = |panel: &MapPanelState| return panel.route.as_ref().map(|route| return route.stops().len());
        assert_eq!(stops(&panel), Some(100));

        let map = panel.map.clone().expect("a map is shown");
        panel.travel_by(&map, Travel::Air, StopOrder::Mixed);
        assert!(panel.is_planning(), "another way through so many is looked for beside the window as well");
        plan_to_the_end(&mut panel, &context);
        assert_eq!((stops(&panel), panel.route.as_ref().map(MapRoute::travel)), (Some(100), Some(Travel::Air)));
    }

    #[test]
    fn where_the_save_does_not_say_where_the_player_is_the_map_asks()
    {
        let mut map = map_with(12, [0.0, 0.0]);
        map.model.players.clear();
        let mut panel = MapPanelState::default();
        panel.show(Ok(map.clone()));
        panel.want_route(None);
        assert!(panel.start_asked && panel.takes_a_place() && panel.route.is_none() && !panel.route_wanted);
        panel.drop_asked_route();
        assert!(!panel.takes_a_place() && panel.route.is_none(), "it is given up");

        // The places that were asked for on another page are still the ones it goes through.
        let some = map.model.markers.iter().take(3).map(MarkerKey::of).collect();
        panel.want_route_through(some);
        assert!(panel.start_asked);
        panel.start_route_at([5.0, 0.0]);
        let route = panel.route.as_ref().expect("a route from there");
        assert_eq!((route.stops().len(), route.here()), (3, [5.0, 0.0]));
        assert!(!panel.start_asked);

        panel.want_route(None);
        panel.want_route(Some([1.0, 0.0]));
        assert!(!panel.start_asked && panel.route.is_some(), "a start that is known is not asked for");
    }

    #[test]
    fn a_route_for_a_short_time_is_planned_and_made_longer_beside_the_window()
    {
        let context = egui::Context::default();
        let mut map = map_with(40, [0.0, 0.0]);
        // One unit in a second.
        map.model.layout.routes.air_speed = Some(1.0);
        let mut panel = MapPanelState { route_minutes: Some(0), travel: Travel::Air, ..MapPanelState::default() };
        panel.show(Ok(map.clone()));
        panel.want_route(None);
        plan_to_the_end(&mut panel, &context);
        let count = |panel: &MapPanelState| return panel.route.as_ref().map(|route| return (route.stops().len(), route.later()));
        assert_eq!(count(&panel), Some((1, 39)), "one stop is always there");
        panel.take_time(&map, None);
        plan_to_the_end(&mut panel, &context);
        assert_eq!(count(&panel), Some((40, 0)));
        // All of it is done, and the player has gone on: the next stretch begins there.
        panel.take_time(&map, Some(0));
        plan_to_the_end(&mut panel, &context);
        let first = panel.route.as_ref().and_then(|route| return route.next_stop()?.first_item().cloned()).expect("the first stop");
        for marker in map.model.markers.iter_mut().filter(|marker| return MarkerKey::of(marker) == first)
        {
            marker.state = MarkerState::Done;
        }
        map.model.players = vec![PlayerPlace { world: [30.0, 0.0], ..map.model.players.first().expect("the player").clone() }];
        panel.show(Ok(map.clone()));
        assert!(panel.route.as_ref().is_some_and(|route| return route.next_stop().is_none() && route.later() == 39));
        panel.take_time(&map, Some(0));
        plan_to_the_end(&mut panel, &context);
        let route = panel.route.as_ref().expect("the next stretch");
        assert_eq!((route.here(), route.stops().len(), route.next_stop().map(|stop| return stop.world)), ([30.0, 0.0], 1, Some([30.0, 0.0])));
        // The saves tell a slower pace than was reckoned with.
        panel.take_time(&map, Some(4));
        plan_to_the_end(&mut panel, &context);
        assert_eq!(count(&panel).map(|(stops, _)| return stops), Some(2), "two minutes are reckoned for each");
        panel.take_pace(Some(240.0));
        plan_to_the_end(&mut panel, &context);
        assert_eq!(count(&panel).map(|(stops, _)| return stops), Some(1));
        panel.take_pace(Some(60.0));
        assert!(!panel.is_planning(), "a pace that changes a little plans nothing anew");
        // The time holds for the next route as well.
        panel.take_time(&map, Some(0));
        panel.want_route_through(map.model.markers.iter().take(3).map(MarkerKey::of).collect());
        plan_to_the_end(&mut panel, &context);
        assert_eq!(count(&panel), Some((1, 1)), "one of the three is done");
    }

    #[test]
    fn a_save_that_comes_meanwhile_has_a_route_of_its_own()
    {
        let context = egui::Context::default();
        let mut panel = MapPanelState::default();
        panel.show(Ok(map_with(100, [0.0, 0.0])));
        panel.want_route(None);
        panel.follow_planning(&context);
        assert!(panel.is_planning());
        panel.show(Ok(map_with(80, [0.0, 0.0])));
        plan_to_the_end(&mut panel, &context);
        assert_eq!(panel.route.as_ref().map(|route| return route.stops().len()), Some(80), "the way through what is left now");
    }
}
