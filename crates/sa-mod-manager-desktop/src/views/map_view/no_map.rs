//! What stands on the Map tab for a game whose files give neither a picture
//! nor the place of anything.

use eframe::egui;
use super::own_map::own_map_hint;
use super::super::cards::{card, heading};
use super::super::compact_text::as_sentence;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::super::theme::{self, colors};
use super::super::super::window::ShownMap;
use std::path::Path;

/// The card is no wider than what is pleasant to read.
const CARD_WIDTH: f32 = 560.0;

/// So much of the free height is above the card.
const ROOM_ABOVE: f32 = 0.1;

/// The same card where only the picture is missing, and how high above the middle of
/// the map it begins.
const NO_PICTURE_WIDTH: f32 = 440.0;
const NO_PICTURE_SHARE: f32 = 0.36;

/// How the note begins that says why there is no picture.
const NO_PICTURE: &str = "No map picture: ";

/// Whether there is nothing at all to draw.
pub(super) fn has_no_map(map: &ShownMap) -> bool
{
    return map.picture.is_none() && map.model.markers.is_empty();
}

/// Say why there is no map, and what can be done. True when the user wants the
/// checklist instead.
pub(super) fn no_map_card(ui: &mut egui::Ui, map: &ShownMap, game_root: &Path) -> bool
{
    let mut wants_checklist = false;
    ui.add_space(ui.available_height() * ROOM_ABOVE);
    let width = CARD_WIDTH.min(ui.available_width());
    let side = ((ui.available_width() - width) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(side);
        ui.vertical(|ui| {
            ui.set_width(width);
            card(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| heading(ui, Icon::Map, &hints::map::NO_MAP_YET));
                for note in map.model.notes()
                {
                    ui.horizontal_top(|ui| {
                        Icon::Warning.show(ui, 16.0, colors(ui).warning);
                        ui.add(egui::Label::new(theme::muted(ui, as_sentence(reason_of(note)))).wrap());
                    });
                }
                if labeled_button(ui, Icon::Completion, "See what is left in the checklist", Weight::Main).explained(&hints::map::SEE_CHECKLIST).clicked()
                {
                    wants_checklist = true;
                }
                ui.separator();
                ui.label(theme::strong(ui, "A map of your own", theme::BODY_SIZE)).explained(&hints::map::OWN_MAP);
                own_map_hint(ui, "You can add places and a picture yourself, in this file:", game_root);
            });
        });
    });
    return wants_checklist;
}

/// Say in the middle of an empty map why it has no picture. The list beside it still
/// has all there is to do.
pub(super) fn no_picture_card(ui: &mut egui::Ui, canvas: egui::Rect, map: &ShownMap)
{
    let width = NO_PICTURE_WIDTH.min(canvas.width() - 48.0);
    let area = egui::Rect::from_center_size(canvas.center(), egui::vec2(width, canvas.height() * NO_PICTURE_SHARE));
    let mut over = ui.new_child(egui::UiBuilder::new().id_salt("no_map_picture").max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
    card(&mut over, |ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        ui.horizontal(|ui| heading(ui, Icon::Map, &hints::map::NO_PICTURE));
        let reasons = map.model.notes().iter().filter_map(|note| return note.strip_prefix(NO_PICTURE));
        for reason in reasons
        {
            ui.add(egui::Label::new(theme::muted(ui, as_sentence(reason))).wrap());
        }
        ui.add(egui::Label::new("The list beside it works all the same: it has everything that is left to do.").wrap());
    });
}

/// A note without the words that the heading says already.
fn reason_of(note: &str) -> &str
{
    return note.strip_prefix("No markers: ").unwrap_or(note);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_note_does_not_say_twice_that_there_are_no_markers()
    {
        assert_eq!(reason_of("No markers: the scripts are locked"), "the scripts are locked");
        assert_eq!(reason_of("No map picture: no tiles"), "No map picture: no tiles");
    }
}
