//! The parts at the bottom of the map's list: what the map lacks, the files in
//! which the user can add to it, and placing the markers by hand.

use eframe::egui;
use super::super::cards::{fold, overline};
use super::super::hint::Explained;
use super::super::hints;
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

/// All that is to be said of the map itself, in one fold: what it lacks and why, how
/// the user can supply it, and how to put its markers right.
pub(super) fn about_this_map(ui: &mut egui::Ui, panel: &mut MapPanelState, map: &ShownMap, game_root: &Path) -> Option<MapAction>
{
    if let Some(reason) = map.model.layout.transform.uncalibrated_reason()
    {
        ui.label(format!("The markers cannot be placed yet: {reason}."));
    }
    let notes = map.model.notes();
    let title = match notes.len()
    {
        0 => "About this map".to_string(),
        1 => "About this map (1 note)".to_string(),
        count => format!("About this map ({count} notes)"),
    };
    // Without a picture there is nothing to place a marker on.
    let is_placing = panel.calibrating || (map.picture.is_some() && !map.can_place_markers());
    let mut action = None;
    let whole = fold(title.as_str()).id_salt("about_this_map").open(is_placing.then_some(true)).show(ui, |ui| {
        if map.picture.is_some()
        {
            action = calibration_controls(ui, panel, map, game_root);
        }
        // What is read once would stand between the button and the list.
        if panel.calibrating
        {
            return;
        }
        ui.add_space(6.0);
        overline(ui, &hints::map::MAP_NOTES);
        for note in notes
        {
            ui.label(note);
        }
        own_map_hint(ui, "A picture or places of your own go in", game_root);
    });
    whole.header_response.explained(hints::map::ABOUT_MAP.named(title.as_str()));
    return action;
}

pub(super) fn own_map_hint(ui: &mut egui::Ui, lead: &str, game_root: &Path)
{
    ui.weak(lead);
    ui.add(egui::Label::new(egui::RichText::new(own_map_path(game_root).display().to_string()).monospace()).wrap())
        .explained(&hints::map::OWN_MAP_FILE)
        .explained_by(|ui| {
            ui.monospace(OWN_MAP_EXAMPLE);
        });
    ui.weak("Then reload the save, above.");
}

/// Placing the map by hand, for a game whose package has no scale or whose
/// files a mod moved.
fn calibration_controls(
    ui: &mut egui::Ui,
    panel: &mut MapPanelState,
    map: &ShownMap,
    game_root: &Path,
) -> Option<MapAction>
{
    let mut action = None;
    let pairs = map.placed_pairs(game_root).len();
    overline(ui, &hints::map::MISPLACED);
    ui.label(
        "Pick a marker in the list, then click where it belongs on the map. Two markers far \
         apart are enough. This changes only your view.",
    );
    ui.horizontal(|ui| {
        let hint = if panel.calibrating { &hints::map::STOP_PLACING } else { &hints::map::PLACE_MARKERS };
        if ui.button(hint.name).explained(hint).clicked()
        {
            panel.calibrating = !panel.calibrating;
            panel.notice = None;
        }
        let refused = if pairs > 0 { "" } else { "You placed no marker yet." };
        if ui.add_enabled(pairs > 0, egui::Button::new("Undo my changes")).explained(hints::map::UNDO_PLACING.refused(refused)).clicked()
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
    return action;
}
