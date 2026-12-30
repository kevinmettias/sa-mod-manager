//! The keys of the map. They work while no text field has the keyboard. The hint of a
//! button says which key does the same, so one that is new belongs there too.

use eframe::egui::{self, Key, Rect, Vec2, vec2};
use super::MapAction;
use super::super::super::window::MapPanelState;
use crate::capabilities::world_map::pins::Hiding;

/// How far one press of an arrow key moves the map, in screen points.
const ARROW_STEP: f32 = 80.0;

const KEY_ZOOM: f32 = 1.35;

/// The place on the search field that Ctrl+F gives the keyboard to.
pub(super) fn search_id() -> egui::Id
{
    return egui::Id::new("map_search");
}

pub(super) fn map_keys(ui: &egui::Ui, panel: &mut MapPanelState, canvas: Rect, picture: Vec2) -> Option<MapAction>
{
    let context = ui.ctx();
    // The keys belong to a dialog that lies over the map.
    if context.memory(|memory| return memory.top_modal_layer().is_some())
    {
        return None;
    }
    if context.input_mut(|input| return input.consume_key(egui::Modifiers::COMMAND, Key::F))
    {
        // The search field is in the list, which is drawn again from the next frame on.
        panel.list_folded = false;
        context.memory_mut(|memory| memory.request_focus(search_id()));
        context.request_repaint();
        return None;
    }
    if context.memory(|memory| return memory.focused().is_some())
    {
        return None;
    }
    let pressed = |key: Key| return context.input(|input| return input.modifiers.is_none() && input.key_pressed(key));
    let arrows = [
        (Key::ArrowLeft, vec2(ARROW_STEP, 0.0)),
        (Key::ArrowRight, vec2(-ARROW_STEP, 0.0)),
        (Key::ArrowUp, vec2(0.0, ARROW_STEP)),
        (Key::ArrowDown, vec2(0.0, -ARROW_STEP)),
    ];
    for (key, step) in arrows
    {
        if pressed(key)
        {
            panel.camera.drag(canvas, picture, step);
        }
    }
    // Plus needs Shift on many keyboards; with Ctrl it is the window's own zoom.
    let typed_plus = context.input(|input| {
        let is_plus = input.key_pressed(Key::Plus) || input.key_pressed(Key::Equals);
        return is_plus && !input.modifiers.command && !input.modifiers.alt;
    });
    if typed_plus
    {
        panel.camera.zoom_about(canvas, picture, canvas.center(), KEY_ZOOM);
    }
    if pressed(Key::Minus)
    {
        panel.camera.zoom_about(canvas, picture, canvas.center(), 1.0 / KEY_ZOOM);
    }
    if pressed(Key::Num0)
    {
        panel.go_home();
    }
    if pressed(Key::B)
    {
        panel.boundaries_shown = !panel.boundaries_shown;
    }
    if pressed(Key::F)
        && let Some(map) = panel.map.clone()
    {
        panel.go_along(&map, !panel.live.is_followed);
    }
    if panel.map.as_ref().is_some_and(|map| return map.has_world()) && pressed(Key::V)
    {
        panel.satellite.turn();
    }
    if panel.map.as_ref().is_some_and(|map| return map.has_world()) && pressed(Key::T)
    {
        panel.flight.turn();
    }
    // G looks at the chosen place, the place under the pointer or the middle of the map from the
    // street: low near the ground and toward the horizon, as somebody standing there would see it.
    if pressed(Key::G)
        && let Some(map) = panel.map.clone().filter(|map| return map.has_world())
    {
        let chosen = panel.selected.as_ref().or(panel.pointed.as_ref());
        let place = chosen.and_then(|key| map.marker(key)).and_then(|marker| return map.place(marker)).unwrap_or(panel.camera.center);
        panel.flight.street(place, map.height_at(place));
    }
    // The hour of the day: [ goes back, ] goes on, and with Shift by three hours at once. It
    // changes the light of the satellite view and of the world in three dimensions alike.
    let hour_keys = context.input(|input| return (input.key_pressed(Key::OpenBracket), input.key_pressed(Key::CloseBracket), input.modifiers.shift));
    if hour_keys.0 || hour_keys.1
    {
        let step = if hour_keys.2 { 3.0_f32 } else { 1.0_f32 };
        panel.flight.turn_the_hour(if hour_keys.1 { step } else { -step });
        let sky = panel.flight.sky();
        panel.satellite.set_sky(sky);
        context.request_repaint();
    }
    // The weather: W goes on to the next one, and the light of the sky changes with it.
    if pressed(Key::W)
    {
        panel.flight.turn_the_weather();
        let sky = panel.flight.sky();
        panel.satellite.set_sky(sky);
        context.request_repaint();
    }
    if pressed(Key::O)
    {
        panel.small_map_hidden = !panel.small_map_hidden;
    }
    if pressed(Key::L)
    {
        panel.list_folded = !panel.list_folded;
    }
    if let Some(key) = panel.selected.clone()
        && context.input(|input| return input.key_pressed(Key::H) && !input.modifiers.command && !input.modifiers.alt)
    {
        let wanted = if context.input(|input| return input.modifiers.shift) { Hiding::Invisible } else { Hiding::Faded };
        let is_so = panel.hiding_of(&key) == Some(wanted);
        return Some(MapAction::Hide(vec![key], (!is_so).then_some(wanted)));
    }
    if panel.map.as_ref().is_some_and(|map| return !map.districts.is_empty()) && pressed(Key::D)
    {
        panel.turn_shares();
    }
    if panel.map.as_ref().is_some_and(|map| return !map.districts.is_empty()) && pressed(Key::A)
    {
        panel.turn_land();
    }
    if pressed(Key::S)
    {
        panel.turn_sessions();
    }
    for (key, is_after) in [(Key::PageUp, false), (Key::PageDown, true)]
    {
        if panel.session.is_some() && pressed(key)
        {
            panel.step_session(is_after);
        }
    }
    // The keys of the world in three dimensions: Home turns north up again as the needle does,
    // and Page Up leans the view toward the horizon while Page Down lifts it back up.
    if panel.flight.is_wanted && pressed(Key::Home)
    {
        panel.flight.turn_compass(panel.live.is_followed);
    }
    if panel.flight.is_wanted && panel.session.is_none()
    {
        if pressed(Key::PageUp)
        {
            panel.flight.lean(0.0, 0.12);
        }
        if pressed(Key::PageDown)
        {
            panel.flight.lean(0.0, -0.12);
        }
    }
    if panel.start_asked && pressed(Key::Escape)
    {
        return Some(MapAction::DropAskedRoute);
    }
    // The card of a place lies over that of the session, and goes first.
    if panel.session.is_some() && panel.selected.is_none() && panel.pins.selected.is_none() && pressed(Key::Escape)
    {
        panel.close_session();
        return None;
    }
    let is_nothing_picked = panel.selected.is_none() && panel.pins.selected.is_none() && panel.outlined.is_empty();
    if panel.shares_shown && is_nothing_picked && pressed(Key::Escape)
    {
        panel.turn_shares();
        return None;
    }
    if panel.land_shown && is_nothing_picked && pressed(Key::Escape)
    {
        // What lies over the map goes first.
        if panel.other_lands.laid.take().is_none()
        {
            panel.turn_land();
        }
        return None;
    }
    if panel.shown_way.is_some() && pressed(Key::Escape)
    {
        return Some(MapAction::EndRide);
    }
    if panel.shown_way.is_some() && pressed(Key::Space)
    {
        return Some(MapAction::HoldRide);
    }
    if pressed(Key::R) && (panel.can_ride_along() || panel.shown_way.is_some())
    {
        return Some(if panel.shown_way.is_some() { MapAction::EndRide } else { MapAction::RideAlong });
    }
    let has_route = panel.route.is_some();
    return if pressed(Key::Escape) { Some(MapAction::Deselect) }
        else if has_route && pressed(Key::N) { Some(MapAction::StepRoute(true)) }
        else if has_route && pressed(Key::P) { Some(MapAction::StepRoute(false)) }
        else { None };
}
