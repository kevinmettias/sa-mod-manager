//! The card of the selected marker, over the top right corner of the map.

use eframe::egui::{self, pos2};
use super::MapAction;
use super::super::state_marks::{state_color, state_word};
use super::super::super::san_andreas_mod_ui::ShownMap;
use crate::capabilities::world_map::{MapMarker, MarkerState};

const CARD_WIDTH: f32 = 280.0;
const CARD_MARGIN: f32 = 12.0;

pub(super) fn marker_card(
    ui: &egui::Ui,
    canvas: egui::Rect,
    map: &ShownMap,
    marker: &MapMarker,
) -> Option<MapAction>
{
    let mut action = None;
    let from_right = CARD_WIDTH + CARD_MARGIN * 3.0;
    let corner = pos2(canvas.right() - from_right, canvas.top() + CARD_MARGIN);
    egui::Area::new(egui::Id::new("map_marker_card")).fixed_pos(corner).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_width(CARD_WIDTH);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(&marker.item_name).heading()).wrap());
            });
            ui.horizontal(|ui| {
                ui.label(map.category_name(&marker.category));
                ui.colored_label(state_color(marker.state), state_word(marker.state));
            });
            match marker.world
            {
                Some([x, y]) => ui.monospace(format!("{x:.1}, {y:.1}")).on_hover_text("Position in the game world"),
                None => ui.weak("The game's files give no position for it."),
            };
            if marker.state == MarkerState::Unknown
            {
                ui.weak("The save does not record this item. You can mark it yourself:");
                ui.horizontal(|ui| {
                    if ui.button("Done").clicked()
                    {
                        action = Some(MapAction::MarkSelected(true));
                    }
                    if ui.button("Missing").clicked()
                    {
                        action = Some(MapAction::MarkSelected(false));
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Copy link").on_hover_text("The command that opens the map on this marker").clicked()
                {
                    ui.ctx().copy_text(format!(
                        "sa-mod-manager map --marker {}:{}:{} --open",
                        marker.package, marker.category, marker.item_id
                    ));
                }
                if ui.button("Close").clicked()
                {
                    action = Some(MapAction::Deselect);
                }
            });
        });
    });
    return action;
}
