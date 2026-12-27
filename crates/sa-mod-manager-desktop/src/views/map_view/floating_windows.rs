//! The windows that lie over the map: the bar of the route and the card of a
//! place. What the map writes goes around them.

use eframe::egui::{self, Rect};
use super::super::super::window::{MapPanelState, ShownMap};

pub(super) const ROUTE_BAR: &str = "map_route_bar";
pub(super) const MARKER_CARD: &str = "map_marker_card";
pub(super) const PIN_CARD: &str = "map_pin_card";

/// Where a window of that name was drawn last. One that is closed since has a
/// place too.
fn place_of(context: &egui::Context, name: &str) -> Option<Rect>
{
    return context.memory(|memory| return memory.area_rect(egui::Id::new(name)));
}

/// Where the card of the selected place or pin lies.
pub(super) fn card_over_map(context: &egui::Context, panel: &MapPanelState, map: &ShownMap) -> Option<Rect>
{
    let name = match (panel.pins.selected_pin(), panel.selected_marker(map))
    {
        (Some(_), _) => PIN_CARD,
        (None, Some(_)) => MARKER_CARD,
        (None, None) => return None,
    };
    return place_of(context, name);
}

/// The most of the map's height the bar may take for more to stand on it. On a
/// narrow map it has several lines.
const MOST_OF_HEIGHT: f32 = 0.12;

/// Where those that are open lie. They are drawn after the map and are as large
/// as their words, so this is where they were a moment ago.
pub(super) struct WindowsOverMap
{
    route_bar: Option<Rect>,
    card: Option<Rect>,
}

impl WindowsOverMap
{
    pub(super) fn of(context: &egui::Context, panel: &MapPanelState, map: &ShownMap) -> Self
    {
        let route_bar = panel.route.as_ref().and_then(|_| return place_of(context, ROUTE_BAR));
        return Self { route_bar, card: card_over_map(context, panel, map) };
    }

    pub(super) fn all(&self) -> impl Iterator<Item = Rect>
    {
        return [self.route_bar, self.card].into_iter().flatten();
    }

    /// The line that what lies at the foot of the map stands on: the lower edge,
    /// or the bar of the route. None where the bar takes the room for it.
    pub(super) fn floor(&self, canvas: Rect) -> Option<f32>
    {
        return match self.route_bar
        {
            Some(bar) => (bar.height() <= canvas.height() * MOST_OF_HEIGHT).then(|| return bar.top()),
            None => Some(canvas.bottom()),
        };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::{pos2, vec2};
    use super::super::super::super::window::sample_map;

    const CANVAS: Rect = Rect { min: pos2(0.0, 0.0), max: pos2(800.0, 600.0) };

    /// A frame that draws a window of that name, as the page does after the map.
    fn drawn(context: &egui::Context, name: &str, place: Rect)
    {
        for _ in 0..2
        {
            let _ = context.run(egui::RawInput { screen_rect: Some(CANVAS), ..Default::default() }, |context| {
                egui::Area::new(egui::Id::new(name)).fixed_pos(place.min).show(context, |ui| {
                    ui.allocate_space(place.size());
                });
            });
        }
    }

    #[test]
    fn a_card_is_gone_around_only_while_it_is_open()
    {
        let context = egui::Context::default();
        let map = sample_map();
        let place = Rect::from_min_size(pos2(500.0, 12.0), vec2(200.0, 300.0));
        drawn(&context, MARKER_CARD, place);
        let mut panel = MapPanelState::default();
        assert_eq!(WindowsOverMap::of(&context, &panel, &map).all().count(), 0);
        panel.select(map.model.markers.first().expect("the sample has markers"));
        let open: Vec<Rect> = WindowsOverMap::of(&context, &panel, &map).all().collect();
        assert_eq!(open, [place]);
    }

    #[test]
    fn without_a_route_the_foot_of_the_map_is_its_edge()
    {
        let context = egui::Context::default();
        drawn(&context, ROUTE_BAR, Rect::from_min_size(pos2(200.0, 520.0), vec2(400.0, 60.0)));
        let windows = WindowsOverMap::of(&context, &MapPanelState::default(), &sample_map());
        assert_eq!(windows.floor(CANVAS), Some(CANVAS.bottom()));
    }

    #[test]
    fn on_a_low_bar_there_is_room_and_on_a_high_one_none()
    {
        let bar = |height: f32| return WindowsOverMap { route_bar: Some(Rect::from_min_size(pos2(200.0, 400.0), vec2(400.0, height))), card: None };
        assert_eq!(bar(60.0).floor(CANVAS), Some(400.0));
        assert_eq!(bar(150.0).floor(CANVAS), None);
    }
}
