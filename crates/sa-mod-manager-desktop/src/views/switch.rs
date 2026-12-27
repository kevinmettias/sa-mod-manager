//! A switch: on or off, with a knob that slides from one side to the other.

use eframe::egui::{self, CornerRadius, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use crate::theme::{self, colors};

const TRACK: Vec2 = vec2(32.0, 18.0);
const KNOB: f32 = 6.0;

/// The room between a switch and its name.
const NAME_GAP: f32 = 9.0;

/// The room between the knob and the end of the track.
const KNOB_INSET: f32 = 9.0;

/// Draw a switch in the middle of `area`. A click anywhere on `area` counts.
pub(super) fn switch(ui: &mut egui::Ui, area: Rect, id: egui::Id, is_on: bool, name: &str) -> egui::Response
{
    let response = ui.interact(area, id, egui::Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, is_enabled, is_on, name));
    draw_switch(ui, area.center(), &response, is_on);
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

/// A switch with its name beside it, for a choice that stands on its own. A
/// click on either counts.
pub(super) fn switch_line(ui: &mut egui::Ui, is_on: &mut bool, name: &str) -> egui::Response
{
    let beside = TRACK.x + NAME_GAP;
    // In a line that wraps, what is left of the line does not limit the name.
    let width = if ui.layout().main_wrap() { ui.max_rect().width() } else { ui.available_width() };
    let ink = colors(ui).text;
    let letters = ui.painter().layout(name.to_string(), egui::TextStyle::Body.resolve(ui.style()), ink, (width - beside).max(0.0));
    let height = letters.size().y.max(ui.spacing().interact_size.y);
    let (line, mut response) = ui.allocate_exact_size(vec2(beside + letters.size().x, height), egui::Sense::click());
    if response.clicked()
    {
        *is_on = !*is_on;
        response.mark_changed();
    }
    let (is_enabled, is_on) = (ui.is_enabled(), *is_on);
    response.widget_info(|| return egui::WidgetInfo::selected(egui::WidgetType::Checkbox, is_enabled, is_on, name));
    let middle = line.center().y;
    draw_switch(ui, pos2(line.left() + TRACK.x / 2.0, middle), &response, is_on);
    ui.painter().galley(pos2(line.left() + beside, middle - letters.size().y / 2.0), letters, ink);
    return response.on_hover_cursor(egui::CursorIcon::PointingHand);
}

fn draw_switch(ui: &egui::Ui, middle: Pos2, response: &egui::Response, is_on: bool)
{
    let colors = colors(ui);
    let on = ui.ctx().animate_bool_responsive(response.id, is_on);
    let is_near = response.hovered() || response.has_focus();
    let track = Rect::from_center_size(middle, TRACK);
    let ground = theme::mixed(if is_near { colors.pressed } else { colors.sunken }, colors.accent, on);
    let edge = theme::mixed(if is_near { colors.muted } else { colors.faint }, colors.accent, on);
    let painter = ui.painter();
    painter.rect(track, CornerRadius::same(9), ground, Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    let knob = pos2(egui::lerp(track.left() + KNOB_INSET..=track.right() - KNOB_INSET, on), track.center().y);
    painter.circle_filled(knob, if is_near { KNOB + 0.6 } else { KNOB }, theme::mixed(colors.muted, colors.on_accent, on));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Draw a switch with a name for one frame, and tell where it stands and
    /// whether it says that it changed.
    fn frame(context: &egui::Context, events: Vec<egui::Event>, is_on: &mut bool) -> (Rect, bool)
    {
        let mut told = (Rect::NOTHING, false);
        let _ = context.run(egui::RawInput { events, ..egui::RawInput::default() }, |context| {
            egui::CentralPanel::default().show(context, |ui| {
                let response = switch_line(ui, is_on, "Look when the manager starts");
                told = (response.rect, response.changed());
            });
        });
        return told;
    }

    #[test]
    fn a_click_on_the_name_turns_the_switch()
    {
        let context = egui::Context::default();
        let mut is_on = false;
        let (line, is_changed) = frame(&context, Vec::new(), &mut is_on);
        assert!(!is_changed && !is_on);
        let on_the_name = pos2(line.right() - 4.0, line.center().y);
        let press = |pressed: bool| {
            return egui::Event::PointerButton { pos: on_the_name, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        };
        frame(&context, vec![egui::Event::PointerMoved(on_the_name), press(true)], &mut is_on);
        let (_, is_changed) = frame(&context, vec![press(false)], &mut is_on);
        assert!(is_changed && is_on);
    }
}
