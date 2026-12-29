//! What a search over all mods or a folder found, file by file.

use std::path::{Path, PathBuf};
use eframe::egui;
use super::super::super::window::{BytesPanelState, ManyRow};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, thousands};
use super::beside::{leading_line, mono};
use crate::byte_editing::listing::readable;
use crate::byte_editing::values::hex;
use crate::prelude::AppError;
use crate::theme;

/// So many bytes of a place are shown beside it.
const SHOWN_BYTES: usize = 12;

/// The two buttons that begin such a search.
pub(super) fn buttons(ui: &mut egui::Ui, panel: &mut BytesPanelState, game_root: &Path) -> Result<(), AppError>
{
    let is_empty = panel.search.is_empty();
    let why_not = if is_empty { "Type what to find first." } else { "" };
    let mut done = Ok(());
    ui.add_enabled_ui(!is_empty && !panel.many.is_busy(), |ui| {
        if labeled_button(ui, Icon::Library, "Find in all mods", Weight::Plain).explained(hints::FIND_IN_MODS.refused(why_not)).clicked()
        {
            done = panel.find_in_many(ui.ctx(), game_root, None);
        }
        if labeled_button(ui, Icon::Folder, "In a folder…", Weight::Plain).explained(hints::FIND_IN_FOLDER.refused(why_not)).clicked()
            && let Some(folder) = rfd::FileDialog::new().set_title("Search all files of a folder").pick_folder()
        {
            done = panel.find_in_many(ui.ctx(), game_root, Some(folder));
        }
    });
    return done;
}

/// Draw the list. Returns the file that is to be opened.
pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<Option<PathBuf>, AppError>
{
    panel.follow_many()?;
    if panel.many.is_busy()
    {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted(ui, "Searching"));
            if labeled_button(ui, Icon::Close, "Stop", Weight::Plain).explained(&hints::STOP_FINDING).clicked()
            {
                panel.stop_many();
            }
        });
        return Ok(None);
    }
    let Some(found) = panel.many.found.clone() else
    {
        return Ok(None);
    };
    let not_read = if found.not_read.is_empty() { String::new() } else { format!(", {} could not be read", thousands(found.not_read.len())) };
    ui.label(theme::muted(ui, format!("In {} of {} files{not_read}", thousands(found.files.len()), thousands(found.searched))));
    let mut chosen = None;
    let area = egui::ScrollArea::vertical().id_salt("bytes_many").auto_shrink([false, false]);
    let height = code_line_height(ui);
    area.show_rows(ui, height, panel.many.rows.len(), |ui, shown| {
        for row in panel.many.rows.get(shown).unwrap_or_default()
        {
            let is_clicked = match *row
            {
                ManyRow::File(file) => found.files.get(file).is_some_and(|file| {
                    let name = if file.group.is_empty() { file.name.clone() } else { format!("{}  \u{b7}  {}", file.group, file.name) };
                    return leading_line(ui, theme::strong(ui, name, theme::SMALL_SIZE), hints::A_FOUND_FILE.now(file.path.display().to_string()));
                }),
                ManyRow::Place(file, place) => found.files.get(file).and_then(|file| return file.places.get(place)).is_some_and(|place| {
                    let bytes = place.bytes.get(..SHOWN_BYTES).unwrap_or(&place.bytes);
                    let inside = place.inside.as_ref().map(|(name, _)| return format!("   in {name}")).unwrap_or_default();
                    return leading_line(ui, mono(format!("  {:08X}  {}  {}{inside}", place.found.at, hex(bytes), readable(bytes))), &hints::A_FOUND_PLACE);
                }),
            };
            if is_clicked
            {
                chosen = Some(*row);
            }
        }
    });
    return Ok(chosen.and_then(|row| return panel.follow_row(row)));
}
