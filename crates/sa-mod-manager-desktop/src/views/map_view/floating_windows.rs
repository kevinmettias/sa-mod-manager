//! The windows that lie over the map: the bar of the route, the card of a place
//! and what a newer save or a time of playing did. What the map writes goes around them.

use eframe::egui::{self, Pos2, Rangef, Rect};
use super::super::super::window::{MapPanelState, ShownMap};
use super::marker_card::CARD_WIDTH;
use super::view_controls::{OVERLAY_MARGIN, PLATE_SIDE, right_of_cards};

pub(super) const ROUTE_BAR: &str = "map_route_bar";
pub(super) const MARKER_CARD: &str = "map_marker_card";
pub(super) const PIN_CARD: &str = "map_pin_card";
pub(super) const VENUE_CARD: &str = "map_venue_card";
pub(super) const CHANGES_CARD: &str = "map_changes_card";

/// Where a window of that name was drawn last. One that is closed since has a
/// place too.
fn place_of(context: &egui::Context, name: &str) -> Option<Rect>
{
    return context.memory(|memory| return memory.area_rect(egui::Id::new(name)));
}

/// Where the card of what is selected lies.
pub(super) fn card_over_map(context: &egui::Context, panel: &MapPanelState, map: &ShownMap) -> Option<Rect>
{
    let name = match (panel.pins.selected_pin(), panel.selected_marker(map))
    {
        (Some(_), _) => PIN_CARD,
        (None, Some(_)) => MARKER_CARD,
        (None, None) if panel.selected_venue(map).is_some() => VENUE_CARD,
        (None, None) => return None,
    };
    return place_of(context, name);
}

/// The most of the map's height the bar may take for more to stand on it. On a
/// narrow map it has several lines.
const MOST_OF_HEIGHT: f32 = 0.12;

/// What stays free between a note and the card, and the least room worth writing in:
/// beside the card, and below it for a note of two lines.
const BESIDE_CARD: f32 = 8.0;
const LEAST_ROOM: f32 = 150.0;
const LEAST_BELOW: f32 = 48.0;

/// Where those that are open lie. They are drawn after the map and are as large
/// as their words, so this is where they were a moment ago.
#[derive(Default)]
pub(super) struct WindowsOverMap
{
    route_bar: Option<Rect>,
    card: Option<Rect>,
    changes: Option<Rect>,
}

impl WindowsOverMap
{
    pub(super) fn of(context: &egui::Context, panel: &MapPanelState, map: &ShownMap) -> Self
    {
        let route_bar = panel.route.as_ref().and_then(|_| return place_of(context, ROUTE_BAR));
        let has_changes = panel.changes.is_some() || panel.session.is_some() || (panel.land_shown && panel.list_folded);
        let changes = if has_changes { place_of(context, CHANGES_CARD) } else { None };
        return Self { route_bar, card: card_over_map(context, panel, map), changes };
    }

    pub(super) fn all(&self) -> impl Iterator<Item = Rect>
    {
        return [self.route_bar, self.card, self.changes].into_iter().flatten();
    }

    /// Where a note that belongs at `corner` starts and how wide it can be. The card is
    /// drawn over it, so it ends before that, or stands under the card where that leaves too
    /// little room: the small map is beside it. None where the bar of the route leaves no
    /// room there either. The note then waits until the card is closed.
    pub(super) fn place_beside_card(&self, corner: Pos2, canvas: Rect) -> Option<(Pos2, f32)>
    {
        let all = canvas.right() - corner.x - BESIDE_CARD;
        let Some(card) = self.card.filter(|card| return card.bottom() > corner.y && card.right() > corner.x) else
        {
            return Some((corner, all));
        };
        let room = card.left() - corner.x - BESIDE_CARD;
        if room >= LEAST_ROOM
        {
            return Some((corner, room));
        }
        let below = Pos2::new(corner.x.max(card.left()), card.bottom() + BESIDE_CARD);
        let buttons = PLATE_SIDE + 2.0 * OVERLAY_MARGIN;
        return (self.top_of_bar(canvas) - below.y >= LEAST_BELOW).then(|| return (below, canvas.right() - buttons - below.x));
    }

    /// Where the bar of the route begins, or the lower edge of the map without one.
    pub(super) fn top_of_bar(&self, canvas: Rect) -> f32
    {
        return self.route_bar.map_or(canvas.bottom(), |bar| return bar.top());
    }

    /// The part of the map that a card can take. It ends above the bar of the route,
    /// where that reaches as far to the right: the last lines of the card would lie
    /// under it.
    pub(super) fn ground_of_card(&self, canvas: Rect) -> Rect
    {
        let left = right_of_cards(canvas) - CARD_WIDTH;
        let Some(bar) = self.route_bar.filter(|bar| return bar.right() > left) else
        {
            return canvas;
        };
        return Rect::from_min_max(canvas.min, Pos2::new(canvas.right(), bar.top().clamp(canvas.top(), canvas.bottom())));
    }

    /// From where to where a strip at that height can be seen: between the buttons at
    /// the sides, and only as far as the card.
    pub(super) fn seen_beside_card(&self, canvas: Rect, height: Rangef) -> Rangef
    {
        let sides = canvas.x_range().shrink(PLATE_SIDE + 2.0 * OVERLAY_MARGIN);
        let card = self.card.filter(|card| return card.bottom() > height.min && card.top() < height.max);
        return Rangef::new(sides.min, card.map_or(sides.max, |card| return sides.max.min(card.left() - BESIDE_CARD)));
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

    #[test]
    fn a_note_ends_before_the_card_or_stands_below_it()
    {
        let corner = Pos2::new(60.0, 10.0);
        let with_card = |left: f32| {
            let card = Rect::from_min_max(Pos2::new(left, 10.0), Pos2::new(left + 340.0, 400.0));
            return WindowsOverMap { card: Some(card), ..WindowsOverMap::default() };
        };
        let canvas = |width: f32| return Rect::from_min_max(Pos2::ZERO, Pos2::new(width, 600.0));
        assert_eq!(with_card(500.0).place_beside_card(corner, canvas(850.0)), Some((corner, 432.0)));
        assert_eq!(with_card(100.0).place_beside_card(corner, canvas(450.0)), Some((Pos2::new(100.0, 408.0), 350.0 - PLATE_SIDE - 2.0 * OVERLAY_MARGIN)));
        let bar = Some(Rect::from_min_max(Pos2::new(12.0, 440.0), Pos2::new(390.0, 580.0)));
        let over_bar = WindowsOverMap { route_bar: bar, ..with_card(100.0) };
        assert_eq!(over_bar.place_beside_card(corner, canvas(450.0)), None, "the note would lie under the bar");
        let without = WindowsOverMap::default();
        assert_eq!(without.place_beside_card(corner, canvas(850.0)), Some((corner, 782.0)));
    }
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
    fn a_card_ends_above_the_bar_that_would_cover_it()
    {
        let with_bar = |right: f32| {
            let bar = Rect::from_min_max(pos2(20.0, 500.0), pos2(right, 580.0));
            return WindowsOverMap { route_bar: Some(bar), ..WindowsOverMap::default() }.ground_of_card(CANVAS);
        };
        assert_eq!(with_bar(CANVAS.right() - 60.0), Rect::from_min_max(CANVAS.min, pos2(CANVAS.right(), 500.0)));
        assert_eq!(with_bar(120.0), CANVAS, "a short bar ends before the card");
        assert_eq!(WindowsOverMap::default().ground_of_card(CANVAS), CANVAS);
    }

    #[test]
    fn a_strip_at_the_foot_ends_before_a_card_that_reaches_down_to_it()
    {
        let beside = |bottom: f32| {
            let card = Rect::from_min_max(pos2(400.0, 12.0), pos2(740.0, bottom));
            return WindowsOverMap { card: Some(card), ..WindowsOverMap::default() }.seen_beside_card(CANVAS, Rangef::new(560.0, 588.0));
        };
        let all = beside(300.0);
        assert!(all.min > CANVAS.left() && (all.center() - CANVAS.center().x).abs() < 0.01, "{all:?}");
        assert_eq!(beside(580.0), Rangef::new(all.min, 400.0 - BESIDE_CARD));
    }

    #[test]
    fn on_a_low_bar_there_is_room_and_on_a_high_one_none()
    {
        let bar = |height: f32| return WindowsOverMap { route_bar: Some(Rect::from_min_size(pos2(200.0, 400.0), vec2(400.0, height))), ..WindowsOverMap::default() };
        assert_eq!(bar(60.0).floor(CANVAS), Some(400.0));
        assert_eq!(bar(150.0).floor(CANVAS), None);
    }
}
