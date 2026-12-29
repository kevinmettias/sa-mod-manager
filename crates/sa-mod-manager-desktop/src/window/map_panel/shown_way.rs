//! "Show me the way": the map goes along a planned route as it goes along with a player, who
//! is not there. In three dimensions the camera is behind them. Afterwards everything is as it
//! was before: the route, the part of the map that was shown, and which map that is.

use eframe::egui;
use super::{MapPanelState, ShownMap};
use super::super::map_camera::MapCamera;
use super::super::map_route::{MapRoute, Ride};
use crate::capabilities::world_map::LivePlayer;

pub(crate) struct ShownWay
{
    pub(crate) ride: Ride,
    /// The route as it was planned. The one of the panel goes on with the ride.
    planned: MapRoute,
    camera: MapCamera,
    /// The world in three dimensions was opened for it.
    has_opened_world: bool,
    /// The map goes along by now. When it no longer does, somebody has moved it.
    is_under_way: bool,
}

impl MapPanelState
{
    /// Whether there is a way that can be shown.
    pub(crate) fn can_ride_along(&self) -> bool
    {
        return self.shown_way.is_none() && self.route.as_ref().is_some_and(|route| return !route.ahead().is_empty());
    }

    pub(crate) fn ride_along(&mut self, map: &ShownMap)
    {
        self.end_ride(true);
        let Some((planned, ride)) = self.route.clone().and_then(|route| return Ride::along(&route).map(|ride| return (route, ride))) else
        {
            return;
        };
        let has_opened_world = map.has_world() && !self.flight.is_wanted;
        if has_opened_world
        {
            self.flight.turn();
        }
        self.flight.end_visit();
        self.shown_way = Some(ShownWay { ride, planned, camera: self.live.view_to_keep(self.camera), has_opened_world, is_under_way: false });
        // A card that was just opened would let the map stand still for a moment.
        (self.card_opened, self.follow_wanted) = (false, true);
    }

    /// Show no way any more. `goes_back` also brings back what the map showed before.
    pub(crate) fn end_ride(&mut self, goes_back: bool)
    {
        let Some(way) = self.shown_way.take() else
        {
            return;
        };
        self.route = self.route.take().map(|_| return way.planned);
        self.live.stand_nowhere();
        self.follow_wanted = false;
        if goes_back
        {
            self.camera = way.camera;
            if way.has_opened_world && self.flight.is_wanted
            {
                self.flight.turn();
            }
        }
    }

    /// Go on along the way that is shown.
    pub(super) fn go_on_riding(&mut self, context: &egui::Context, map: &ShownMap)
    {
        if let Some(share) = self.ride_wanted.filter(|_| return self.can_ride_along() && !self.route_wanted)
        {
            self.ride_along(map);
            self.ride_wanted = None;
            let stop = self.shown_way.as_mut().and_then(|way| return way.ride.hold_at(f64::from(share)));
            if let Some((route, stop)) = self.route.as_mut().zip(stop)
            {
                route.go_to(&map.model, stop);
            }
        }
        let is_followed = self.live.is_followed;
        let Some(way) = &mut self.shown_way else
        {
            return;
        };
        if (way.is_under_way && !is_followed) || self.route.is_none()
        {
            self.end_ride(false);
            return;
        }
        way.is_under_way = is_followed;
        let is_opening = map.has_world() && self.flight.is_wanted && !self.flight.is_ready() && self.flight.failure().is_none();
        let seconds = if is_opening || !is_followed || context.style().animation_time <= 0.0 { 0.0 } else { context.input(|input| return input.stable_dt) };
        let next = way.ride.go(f64::from(seconds));
        if let Some((world, forward)) = way.ride.place()
        {
            self.live.posed = Some(LivePlayer { world, height: None, forward, is_outdoors: true });
        }
        if let Some((stop, route)) = next.zip(self.route.as_mut())
        {
            route.go_to(&map.model, stop);
        }
        if way.ride.is_over()
        {
            self.end_ride(true);
        }
        else if !way.ride.is_held
        {
            context.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::tests::sample_map;
    use crate::capabilities::world_map::route::{StopOrder, Travel};
    use std::sync::Arc;

    /// A panel with a route through the sample map, by air: it has no roads.
    fn panel() -> (MapPanelState, Arc<ShownMap>)
    {
        let map = Arc::new(sample_map());
        let route = MapRoute::plan(&map.model, (Travel::Air, StopOrder::Mixed), [0.0, 0.0], map.model.markers.iter());
        let panel = MapPanelState { map: Some(Arc::clone(&map)), route, ..MapPanelState::default() };
        assert!(panel.can_ride_along(), "the sample has something that is missing");
        return (panel, map);
    }

    fn frames(panel: &mut MapPanelState, map: &ShownMap, count: usize)
    {
        let context = egui::Context::default();
        for frame in 0..count
        {
            // cast: allow a test has a few thousand frames
            let input = egui::RawInput { time: Some(frame as f64 * 0.05), predicted_dt: 0.05, ..Default::default() };
            let _ = context.run(input, |context| {
                panel.go_on_riding(context, map);
                panel.follow_player(context, None);
            });
        }
    }

    #[test]
    fn the_map_goes_along_the_route_and_everything_is_as_before_when_it_is_over()
    {
        let (mut panel, map) = panel();
        let (route, camera) = (panel.route.clone(), panel.camera);
        panel.ride_along(&map);
        assert!(!panel.can_ride_along(), "it is shown already");
        frames(&mut panel, &map, 3);
        assert!(panel.live.is_followed && panel.live.mark().is_some());
        let stands = |panel: &MapPanelState| return panel.map.as_ref().map(|map| return map.model.players.iter().map(|player| return player.world).collect::<Vec<_>>());
        let began = stands(&panel);
        frames(&mut panel, &map, 20);
        assert!(stands(&panel) == began && began.is_some_and(|players| return players.len() == 1), "one of them rides, and the lists count from where that began");
        frames(&mut panel, &map, 8000);
        assert!(panel.shown_way.is_none() && !panel.live.is_followed && panel.live.mark().is_none());
        assert!(panel.route == route, "the stops are still ahead");
        assert!((panel.camera.zoom - camera.zoom).abs() < 1e-6 && panel.camera.center.distance(camera.center) < 1e-6);
    }

    #[test]
    fn who_moves_the_map_stays_where_they_are_then()
    {
        let (mut panel, map) = panel();
        let route = panel.route.clone();
        panel.ride_along(&map);
        frames(&mut panel, &map, 30);
        panel.camera.look_at(egui::pos2(0.9, 0.9), 7.0);
        frames(&mut panel, &map, 3);
        assert!(panel.shown_way.is_none() && panel.route == route);
        assert!((panel.camera.zoom - 7.0).abs() < 1e-6, "nobody takes them back");
    }

    #[test]
    fn a_way_that_is_held_stays_there()
    {
        let (mut panel, map) = panel();
        panel.ride_along(&map);
        frames(&mut panel, &map, 40);
        if let Some(way) = &mut panel.shown_way
        {
            way.ride.is_held = true;
        }
        let place = |panel: &MapPanelState| return panel.shown_way.as_ref().and_then(|way| return way.ride.place());
        let before = place(&panel);
        frames(&mut panel, &map, 40);
        assert!(before.is_some() && place(&panel) == before && panel.live.is_followed);
        panel.end_ride(true);
        assert!(panel.shown_way.is_none() && panel.route.is_some());
    }
}
