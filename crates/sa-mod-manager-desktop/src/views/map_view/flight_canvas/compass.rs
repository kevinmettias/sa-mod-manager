//! The needle that shows where north is in a world that can be turned.

use eframe::egui::{self, Align2, Color32, Rect, Stroke, Vec2};

use super::super::view_controls::ControlPlates;

use super::super::super::hint::Explained;
use super::super::super::hints;
use super::super::super::super::theme::{self, colors};
use super::super::super::super::window::MapPanelState;
use super::sight::along;

const COMPASS: f32 = 42.0;
const NORTH: Color32 = Color32::from_rgb(235, 84, 76);

/// The room it takes: on top of the column of buttons, so that it covers nothing else.
pub(super) fn compass_plate(controls: &ControlPlates) -> Rect
{
    return Rect::from_center_size(controls.above_column(COMPASS), Vec2::splat(COMPASS));
}

/// Shows where north is. A click turns that up again.
pub(super) fn compass(ui: &mut egui::Ui, panel: &mut MapPanelState, plate: Rect)
{
    let middle = plate.center();
    let response = ui.interact(plate, ui.id().with("flight_compass"), egui::Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hints::map::COMPASS.name));
    let heading = panel.flight.pose().heading;
    let colors = colors(ui);
    let painter = ui.painter();
    painter.circle(middle, COMPASS / 2.0, colors.surface, Stroke::new(1.0_f32, if response.hovered() { colors.accent } else { colors.line }));
    let north = Vec2::angled(-heading - std::f32::consts::FRAC_PI_2);
    let aside = north.rot90();
    let tip = |way: f32| return along(middle, north, way * 13.0);
    for (way, color) in [(1.0, NORTH), (-1.0, colors.muted)]
    {
        painter.add(egui::Shape::convex_polygon(vec![tip(way), along(middle, aside, 4.5), along(middle, aside, -4.5)], color, Stroke::NONE));
    }
    painter.text(along(middle, north, 17.5), Align2::CENTER_CENTER, "N", theme::strong_font(ui.style(), 8.5), colors.text);
    if response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(&hints::map::COMPASS).clicked()
    {
        // The nearest whole turn, or it would spin around as often as it was turned.
        let whole = (panel.flight.wanted.heading / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        panel.flight.wanted.heading = whole;
    }
}
