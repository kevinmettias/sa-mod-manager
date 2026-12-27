//! The parts at the bottom of the map's list: what the map lacks, the files in
//! which the user can add to it, and placing the markers by hand.

use eframe::egui;
use std::path::Path;
use super::MapAction;
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::world_map::own_files::own_map_path;

/// What a user's own map file can hold, shown over its path.
const OWN_MAP_EXAMPLE: &str = r#"[picture]
file = "map.png"                 # a PNG or JPEG beside this file

[[layer]]
category = "letter-scraps"       # a checklist category
positions = [[100.0, -200.0]]  # one place for each item, in order

[[layer]]
category = "missions"            # or places by the items' ids
places = { "prologue" = [300.0, -400.0] }"#;

/// What the map lacks and why, and how the user can supply it.
pub(super) fn map_notes(ui: &mut egui::Ui, map: &ShownMap, game_root: &Path)
{
    let notes = map.model.notes();
    let title = match notes.len()
    {
        0 => "Your own picture or places".to_string(),
        1 => "1 note about this map".to_string(),
        count => format!("{count} notes about this map"),
    };
    egui::CollapsingHeader::new(title).id_salt("map_notes").show(ui, |ui| {
        for note in notes
        {
            ui.label(note);
        }
        own_map_hint(ui, "A picture or places of your own go in", game_root);
    });
}

pub(super) fn own_map_hint(ui: &mut egui::Ui, lead: &str, game_root: &Path)
{
    ui.weak(lead);
    ui.add(egui::Label::new(egui::RichText::new(own_map_path(game_root).display().to_string()).monospace()).wrap())
        .on_hover_ui(|ui| {
            ui.monospace(OWN_MAP_EXAMPLE);
        });
    ui.weak("Then press Reload.");
}

/// Placing the map by hand, for a game whose package has no scale or whose
/// files a mod moved.
pub(super) fn calibration_controls(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    game_root: &Path,
) -> Option<MapAction>
{
    if let Some(reason) = map.model.layout.transform.uncalibrated_reason()
    {
        ui.label(format!("The markers cannot be placed yet: {reason}."));
    }
    let mut action = None;
    let is_open = (panel.calibrating || !map.can_place_markers()).then_some(true);
    egui::CollapsingHeader::new("Markers in the wrong place?").open(is_open).show(ui, |ui| {
        let pairs = map.placed_pairs(game_root).len();
        ui.label(
            "Pick a marker in the list, then click where it belongs on the map. Two markers far \
             apart are enough. This changes only your view.",
        );
        ui.horizontal(|ui| {
            let text = if panel.calibrating { "Stop placing" } else { "Place markers" };
            if ui.button(text).clicked()
            {
                panel.calibrating = !panel.calibrating;
                panel.notice = None;
            }
            if ui.add_enabled(pairs > 0, egui::Button::new("Undo my changes")).clicked()
            {
                action = Some(MapAction::ClearCalibration);
            }
        });
        ui.weak(match pairs
        {
            0 => "You placed no marker yet.".to_string(),
            1 => "You placed 1 marker; one more is needed.".to_string(),
            count => format!("You placed {count} markers."),
        });
    });
    return action;
}
