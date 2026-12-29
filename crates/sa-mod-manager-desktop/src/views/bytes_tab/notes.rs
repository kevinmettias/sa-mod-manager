//! Beside the bytes: what a person noted about places of the file, and the texts that are in it.

use eframe::egui;
use super::super::super::window::{BytesPanelState, BytesSide};
use super::super::hint::{Explained, Hint};
use super::super::hints::bytes as hints;
use super::super::icons::{ICON_BUTTON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::super::kinds::kind_picker;
use super::super::page_parts::{code_line_height, nothing_here, text_field, thousands, told};
use super::super::search_field::search_field;
use super::beside::{leading_line, mono};
use crate::byte_editing::values::ValueKind;
use crate::prelude::{AppError, fs};
use crate::workspace::file_templates::own_template_folder;
use crate::theme;

/// How the notes can be written out: the ending, what the menu says, and what it is for.
const WAYS_OUT: [(&str, &str, &Hint); 3] = [
    ("hexpat", "As a pattern of ImHex\u{2026}", &hints::AS_PATTERN),
    ("bt", "As a template of 010 Editor\u{2026}", &hints::AS_TEMPLATE),
    ("layout", "As fields of a save layout\u{2026}", &hints::AS_FIELDS),
];

pub(super) fn notes(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let marked = panel.marked();
    let mut done = Ok(());
    ui.horizontal(|ui| {
        ui.label(theme::strong(ui, format!("{:X}", marked.start), theme::BODY_SIZE));
        ui.add(text_field(&mut panel.note.name).hint_text("A name for this place").desired_width(170.0)).explained(&hints::NOTE_NAME);
        kind_picker(ui, "bytes_note_kind", &mut panel.note.kind, &hints::NOTE_KIND);
    });
    ui.horizontal(|ui| {
        ui.add(text_field(&mut panel.note.words).hint_text("How you know, or what it does").desired_width(ui.available_width() - 110.0)).explained(&hints::NOTE_WORDS);
        let why_not = if panel.note.name.trim().is_empty() { "It has no name yet." } else { "" };
        ui.add_enabled_ui(why_not.is_empty(), |ui| {
            if labeled_button(ui, Icon::Plus, "Note", Weight::Main).explained(hints::NOTE_DOWN.refused(why_not)).clicked()
            {
                done = panel.note_down();
            }
        });
    });
    if ValueKind::parse(&panel.note.kind).is_ok_and(|kind| return kind.length().is_none())
    {
        told(ui, "As long as what is marked");
    }
    ui.separator();
    let (mut goes_to, mut goes) = (None, None);
    let Some(open) = &panel.open else
    {
        return done;
    };
    if open.notes.is_empty() && open.noted.is_empty()
    {
        nothing_here(ui, "Nothing is noted yet", "Mark a place, name it, and it is listed here whenever you open this file");
        return done;
    }
    let mut written = Ok(());
    ui.horizontal(|ui| {
        ui.label(theme::muted(ui, format!("{} notes", thousands(open.notes.len().saturating_add(open.noted.len())))));
        let menu = ui.menu_button("Write out", |ui| {
            for (format, words, hint) in WAYS_OUT
            {
                if ui.button(words).explained(hint).clicked()
                {
                    ui.close_menu();
                    let ending = if format == "layout" { "toml" } else { format };
                    let mut dialog = rfd::FileDialog::new().set_title("Write the notes out").set_file_name(format!("notes.{ending}"));
                    // From there a template is found again, and offered for other files.
                    if let Some(own) = own_template_folder().filter(|own| return format != "layout" && fs::create_dir_all(own).is_ok())
                    {
                        dialog = dialog.set_directory(own);
                    }
                    if let Some(path) = dialog.save_file()
                    {
                        written = panel.write_notes_out(&path, format);
                    }
                }
            }
        });
        menu.response.explained(&hints::WRITE_NOTES_OUT);
    });
    let mut shows = None;
    for list in &open.noted
    {
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Close, &hints::FORGET_NOTE).clicked()
            {
                goes = Some(list.name.clone());
            }
            let words = mono(format!("{:08X}  {}: {} records of {} bytes", list.at, list.name, list.count, list.length));
            if leading_line(ui, words, hints::A_NOTED_LIST.named(&list.name))
            {
                shows = open.lists.iter().position(|known| return (known.name.as_str(), known.from) == (list.name.as_str(), list.at));
            }
        });
    }
    egui::ScrollArea::vertical().id_salt("bytes_notes").auto_shrink([false, false]).show_rows(ui, ICON_BUTTON_SIDE, open.notes.len(), |ui, shown| {
        for note in open.notes.get(shown).unwrap_or_default()
        {
            ui.horizontal(|ui| {
                if icon_button(ui, Icon::Close, &hints::FORGET_NOTE).clicked()
                {
                    goes = Some(note.name.clone());
                }
                let value = note.value(&open.file.document).unwrap_or_else(|| return "not in the file any more".to_string());
                let now = format!("{}, {} bytes at {:X}", note.kind, note.length, note.at);
                if leading_line(ui, mono(format!("{:08X}  {} = {value}", note.at, note.name)), hints::A_NOTE.named(&note.name).about(&note.words).now(now))
                {
                    goes_to = Some((note.at, note.length));
                }
            });
        }
    });
    if let Some(name) = goes
    {
        done = panel.forget_note(&name);
    }
    if let Some(index) = shows
    {
        panel.show_known_list(index);
        panel.side = BytesSide::Rows;
    }
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
    return done.and(written);
}

pub(super) fn texts(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    panel.follow_texts(ui.ctx())?;
    search_field(ui, &mut panel.texts.search, ui.available_width(), &hints::SEARCH_TEXTS);
    let Some(found) = &panel.texts.found else
    {
        ui.horizontal(|ui| {
            ui.spinner();
            told(ui, "The file is read");
        });
        return Ok(());
    };
    let sought = panel.texts.search.to_lowercase();
    let wanted: Vec<_> = found.iter().filter(|text| return sought.is_empty() || text.text.to_lowercase().contains(&sought)).collect();
    let mut is_read_again = false;
    ui.horizontal(|ui| {
        ui.label(theme::muted(ui, format!("{} texts", thousands(wanted.len()))));
        is_read_again = labeled_button(ui, Icon::Reload, "Read again", Weight::Plain).explained(&hints::READ_AGAIN).clicked();
    });
    let mut goes_to = None;
    let height = code_line_height(ui);
    egui::ScrollArea::vertical().id_salt("bytes_texts").auto_shrink([false, false]).show_rows(ui, height, wanted.len(), |ui, shown| {
        for text in wanted.get(shown).unwrap_or_default()
        {
            if leading_line(ui, mono(format!("{:08X}  {}", text.at, text.text)), &hints::A_TEXT)
            {
                let bytes = ValueKind::Text(text.kind).encode(&text.text).map_or(1, |bytes| return bytes.len());
                goes_to = Some((text.at, u64::try_from(bytes).unwrap_or(1)));
            }
        }
    });
    if is_read_again
    {
        panel.texts.found = None;
    }
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, length);
    }
    return Ok(());
}
