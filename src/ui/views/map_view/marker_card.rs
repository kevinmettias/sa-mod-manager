//! The card of the selected marker, over the top right corner of the map.

use std::path::Path;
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
    game_root: &Path,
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
            // A mark counts only where the save knows items one by one.
            if let Some(reason) = map.count_only_reason(&marker.category)
            {
                ui.weak(format!("Not known one by one: {reason}."));
            }
            else if marker.state == MarkerState::Unknown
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
                    ui.ctx().copy_text(marker_command(game_root, map, marker));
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

/// The command that opens this marker again: in this game, and in this save
/// when the user picked it.
fn marker_command(game_root: &Path, map: &ShownMap, marker: &MapMarker) -> String
{
    let save = if map.save.is_picked { format!(" {}", quoted(&map.save.path.display().to_string())) } else { String::new() };
    return format!(
        "sa-mod-manager map{save} --install {} --marker {} --open",
        quoted(&game_root.display().to_string()),
        quoted(&format!("{}:{}:{}", marker.package, marker.category, marker.item_id)),
    );
}

/// One argument as PowerShell and Bash read it back unchanged. Between single
/// quotes both leave everything alone, `$` too; they differ only on how a
/// single quote itself is written there, so text with one is put between
/// double quotes. When that text also has a `$` or a backtick, PowerShell's way
/// is used.
fn quoted(text: &str) -> String
{
    if !text.contains('\'')
    {
        return format!("'{text}'");
    }
    if text.contains(['$', '`', '"'])
    {
        return format!("'{}'", text.replace('\'', "''"));
    }
    return format!("\"{text}\"");
}

#[cfg(test)]
mod tests;
