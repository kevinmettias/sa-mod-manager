//! What the pointer and the keys do in the world: go, turn, lean, come closer, and open the
//! menu of a place.

use eframe::egui::{self, Rect, Vec2, vec2};

use super::super::MapAction;
use super::super::canvas::wheel_factor;
use super::super::own_pins::{marker_menu, place_menu};
use super::super::super::super::window::{MapPanelState, MarkerKey, ShownMap};
use super::sight::{Sight, away};
use super::LONGEST_STEP;

/// So far a drag of one point turns and leans the camera.
const TURN: f32 = 0.0055;
const LEAN: f32 = 0.0045;

/// What the other button offers where it is clicked without a drag, as on the map.
pub(super) fn menu(panel: &mut MapPanelState, map: &ShownMap, response: &egui::Response, sight: &Sight<'_>, marker: Option<usize>) -> Option<MapAction>
{
    if response.secondary_clicked()
    {
        panel.menu_place = response.interact_pointer_pos().and_then(|pointer| return sight.under(pointer)).and_then(|place| return map.world_at(place));
        panel.menu_marker = marker.and_then(|marker| return map.model.markers.get(marker)).map(MarkerKey::of);
    }
    let place = panel.menu_place?;
    let marker = panel.menu_marker.as_ref().and_then(|key| return map.model.markers.iter().find(|marker| return key.is(marker)));
    let mut action = None;
    response.context_menu(|ui| {
        if let Some(marker) = marker
        {
            action = marker_menu(ui, map, marker, panel.pins.hiding(marker));
            ui.separator();
        }
        action = place_menu(ui, place).or(action.take());
    });
    return action;
}

/// Drag to go, with the other button to turn and lean, and the wheel to come closer to what
/// the pointer is on.
pub(super) fn fly_by_hand(ui: &egui::Ui, panel: &mut MapPanelState, response: &egui::Response, sight: &Sight<'_>, picture: Vec2)
{
    let moved = response.drag_delta();
    let is_turned = response.dragged_by(egui::PointerButton::Secondary)
        || response.dragged_by(egui::PointerButton::Middle)
        || (response.dragged_by(egui::PointerButton::Primary) && ui.input(|input| return input.modifiers.shift));
    if is_turned
    {
        panel.flight.lean(moved.x * TURN, -moved.y * LEAN);
    }
    else if response.dragged()
        && let Some(by) = response.interact_pointer_pos().and_then(|pointer| return sight.dragged(pointer, moved))
    {
        panel.flight.end_visit();
        go(panel, (response.rect, picture), by);
    }
    let turned = ui.input(|input| return [(egui::Key::Q, -1.0), (egui::Key::E, 1.0)].iter().filter(|(key, _)| return input.key_down(*key)).map(|(_, way)| return *way).sum::<f32>());
    if turned.abs() > 0.0 && !panel.is_covered && ui.memory(|memory| return memory.focused().is_none())
    {
        panel.flight.lean(turned * ui.input(|input| return input.stable_dt).min(LONGEST_STEP) * 1.6, 0.0);
        ui.ctx().request_repaint();
    }
    let Some(pointer) = response.hover_pos() else
    {
        return;
    };
    let factor = if response.double_clicked() { Some(2.0) } else { wheel_factor(ui) };
    if let Some(factor) = factor
    {
        panel.flight.stand_still();
        // Whoever goes along with the player stays with them.
        let held = sight.under(pointer).filter(|_| return !panel.live.is_followed);
        let middle = panel.camera.center;
        panel.glide.by_hand(&mut panel.camera, |camera| camera.zoom_about(response.rect, picture, response.rect.center(), factor));
        if let Some(held) = held
        {
            let (part, way) = (1.0 - 1.0 / factor, away(held, middle));
            go(panel, (response.rect, picture), vec2(way.x * part, way.y * part));
        }
    }
}

/// Let the ground go by, by so much of the map.
fn go(panel: &mut MapPanelState, (canvas, picture): (Rect, Vec2), by: Vec2)
{
    panel.glide.by_hand(&mut panel.camera, |camera| {
        let size = camera.placed(canvas, picture).size();
        camera.drag(canvas, picture, vec2(by.x * size.x, by.y * size.y));
    });
}
