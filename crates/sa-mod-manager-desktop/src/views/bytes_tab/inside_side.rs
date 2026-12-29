//! Beside the bytes: the files that stand inside of the open one, and taking them out.

use eframe::egui;
use super::super::super::window::{BytesPanelState, Preview};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{code_line_height, thousands, told};
use super::super::search_field::search_field;
use super::beside::{leading_line, mono};
use crate::byte_editing::inner_files::InnerFile;
use crate::prelude::{AppError, human_bytes};
use crate::theme;

const PREVIEW_HEIGHT: f32 = 220.0;
/// A small picture is made larger, but its dots not larger than this.
const LARGEST_DOT: f32 = 4.0;

/// What is said about a file in one line.
fn line_of(file: &InnerFile) -> String
{
    let inside = file.packed.map(|packed| return format!("{} of {} in it", human_bytes(packed.length), packed.ending)).unwrap_or_default();
    let words = [human_bytes(file.length), file.note.clone(), inside];
    return format!("{:08X}  {:<4}  {}", file.at, file.ending, words.into_iter().filter(|word| return !word.is_empty()).collect::<Vec<_>>().join("  "));
}

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let followed = panel.follow_inner_files(ui.ctx());
    if let Some(job) = panel.inner.reading.as_ref()
    {
        ui.add(egui::ProgressBar::new(job.part_done()).desired_height(6.0));
        told(ui, "The file is searched for others inside of it");
        return followed;
    }
    search_field(ui, &mut panel.inner.search, ui.available_width(), &hints::SEARCH_INSIDE);
    let wanted: Vec<InnerFile> = panel.inner.wanted().into_iter().cloned().collect();
    let marked = panel.marked_inner_file().cloned();
    let mut taken = None;
    let mut opens = false;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, format!("{} files", thousands(wanted.len()))));
        let is_free = panel.inner.writing.is_none();
        ui.add_enabled_ui(is_free && marked.is_some(), |ui| {
            let why_not = if marked.is_some() { "" } else { "None of the files in the list is marked." };
            if labeled_button(ui, Icon::Export, "Take this one out", Weight::Plain).explained(hints::TAKE_ONE_OUT.refused(why_not)).clicked()
            {
                taken = marked.clone().map(|file| return vec![file]);
            }
        });
        if marked.as_ref().is_some_and(|file| return file.packed.is_some())
            && labeled_button(ui, Icon::Folder, "Open what is in it", Weight::Plain).explained(&hints::OPEN_PACKED).clicked()
        {
            opens = true;
        }
        ui.add_enabled_ui(is_free && !wanted.is_empty(), |ui| {
            let why_not = if wanted.is_empty() { "There is nothing in the list." } else { "" };
            if labeled_button(ui, Icon::Export, "Take all out", Weight::Plain).explained(hints::TAKE_ALL_OUT.refused(why_not)).clicked()
            {
                taken = Some(wanted.clone());
            }
        });
        if wanted.iter().any(|file| return file.packed.is_some())
        {
            ui.checkbox(&mut panel.inner.stays_packed, "Leave them packed").explained(&hints::STAYS_PACKED);
        }
    });
    if let Some(job) = &panel.inner.writing
    {
        ui.add(egui::ProgressBar::new(job.part_done()).desired_height(6.0));
    }
    if let Some(said) = &panel.inner.said
    {
        told(ui, said);
    }
    if panel.inner.found.as_ref().is_some_and(Vec::is_empty)
    {
        told(ui, "No picture, sound, film, font, program, archive or packed part was found in this file. Formats that belong to one game have no common marks, so their files are not in this list");
    }
    let shown = panel.preview(ui.ctx())?;
    match shown
    {
        Some(Preview::Picture(texture)) =>
        {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x).min(PREVIEW_HEIGHT / size.y).min(LARGEST_DOT);
            ui.image((texture.id(), egui::vec2(size.x * scale, size.y * scale))).explained(&hints::INNER_PICTURE);
            ui.add_space(4.0);
        }
        Some(Preview::None(why)) => told(ui, &format!("It cannot be shown here: {why}")),
        None => {}
    }
    let mut goes_to = None;
    let height = code_line_height(ui);
    egui::ScrollArea::vertical().id_salt("bytes_inside").auto_shrink([false, false]).show_rows(ui, height, wanted.len(), |ui, shown| {
        for file in wanted.get(shown).unwrap_or_default()
        {
            if leading_line(ui, mono(line_of(file)), hints::AN_INNER_FILE.now(file.name))
            {
                goes_to = Some((file.at, file.length));
            }
        }
    });
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
    if opens
    {
        return panel.open_packed();
    }
    if let Some(files) = taken
        && let Some(folder) = rfd::FileDialog::new().set_title("A folder for the files").pick_folder()
    {
        panel.take_out_inner(ui.ctx(), files, folder)?;
    }
    return followed;
}
