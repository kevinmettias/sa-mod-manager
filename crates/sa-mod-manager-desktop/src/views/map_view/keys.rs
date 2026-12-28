//! The keys of the map. They work while no text field has the keyboard.

use eframe::egui::{self, Key, Rect, Vec2, vec2};
use super::MapAction;
use super::super::super::window::MapPanelState;
use crate::capabilities::world_map::pins::Hiding;

/// How far one press of an arrow key moves the map, in screen points.
const ARROW_STEP: f32 = 80.0;

const KEY_ZOOM: f32 = 1.35;

/// What the keys do, for the hint of the button that shows the whole map.
pub(super) const KEYS_HINT: &str = "Keys: arrows move, + and - zoom, 0 shows the whole map, \
N and P go along the route, F goes along with you while you play, L folds the list, Ctrl+F searches, \
B shows the boundaries of all districts, D how much is done in each, O the small map, S what each time you played brought, with Page Up and Page Down from one to another, H fades what is selected and Shift+H hides it, Escape closes the card, then the \
boundaries.\n\
Click the name of a city or a district to see its boundary. Ctrl+click picks several districts, by name or by their ground, \
and Ctrl+Shift+click whole cities. Right-click the map to set a pin or start a route.";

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
    let has_route = panel.route.is_some();
    return if pressed(Key::Escape) { Some(MapAction::Deselect) }
        else if has_route && pressed(Key::N) { Some(MapAction::StepRoute(true)) }
        else if has_route && pressed(Key::P) { Some(MapAction::StepRoute(false)) }
        else { None };
}
