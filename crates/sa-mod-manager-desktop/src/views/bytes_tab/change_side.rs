//! The side of the Bytes page for what is marked: marking a part by numbers, calculating with it, copying it, and
//! putting files and patches in and out. The menu of the bytes has the most used of it.

use eframe::egui;
use super::super::super::window::BytesPanelState;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::kinds::kind_picker;
use super::super::page_parts::{picker, text_field, thousands};
use crate::byte_editing::listing::CopyStyle;
use crate::byte_editing::transforms::Transform;
use crate::prelude::AppError;
use crate::theme;

const PLACE_WIDTH: f32 = 90.0;
const WITH_WIDTH: f32 = 130.0;

/// The changes, with the words for them.
const CHANGES: [(&str, &str); 10] = [
    ("fill", "Fill with"), ("xor", "XOR with"), ("and", "AND with"), ("or", "OR with"), ("not", "Turn every bit round"), ("add", "Add"), ("multiply", "Multiply by"),
    ("rotate", "Rotate the bits left by"), ("swap", "Turn round groups of"), ("reverse", "Last byte first"),
];
const STYLES: [(CopyStyle, &str); 6] =
    [(CopyStyle::Hex, "Hex"), (CopyStyle::Text, "Text"), (CopyStyle::C, "C"), (CopyStyle::Rust, "Rust"), (CopyStyle::Python, "Python"), (CopyStyle::Base64, "Base64")];

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = Ok(());
    let marked = panel.marked();
    let length = marked.end.saturating_sub(marked.start);
    ui.label(theme::strong(ui, format!("{:X} to {:X}, {} bytes", marked.start, marked.end.saturating_sub(1).max(marked.start), thousands(usize::try_from(length).unwrap_or(usize::MAX))), theme::BODY_SIZE));
    ui.horizontal_wrapped(|ui| {
        ui.add(text_field(&mut panel.part.from).hint_text("from, in hex").desired_width(PLACE_WIDTH)).explained(&hints::PART_FROM);
        ui.add(text_field(&mut panel.part.length).hint_text("bytes, or 0x").desired_width(PLACE_WIDTH)).explained(&hints::PART_LENGTH);
        if labeled_button(ui, Icon::Area, "Mark it", Weight::Plain).explained(&hints::MARK_PART).clicked()
        {
            done = panel.mark_part();
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let words = CHANGES.iter().find(|(name, _)| return *name == panel.part.name).map_or("Fill with", |(_, words)| return *words);
        let picker = picker("bytes_change").selected_text(words).show_ui(ui, |ui| {
            for (name, words) in CHANGES
            {
                ui.selectable_value(&mut panel.part.name, name.to_string(), words);
            }
        });
        picker.response.explained(&hints::WHICH_CHANGE);
        if Transform::needs_operand(&panel.part.name)
        {
            ui.add(text_field(&mut panel.part.with).desired_width(WITH_WIDTH)).explained(&hints::CHANGE_WITH);
        }
        if Transform::needs_kind(&panel.part.name)
        {
            kind_picker(ui, "bytes_change_kind", &mut panel.part.kind, &hints::CHANGE_KIND);
        }
        if labeled_button(ui, Icon::Check, "Change it", Weight::Main).explained(&hints::CHANGE_MARKED).clicked()
        {
            done = panel.change_marked();
        }
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, "Copy as"));
        done = std::mem::replace(&mut done, Ok(())).and(copy_buttons(ui, panel));
    });
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        if labeled_button(ui, Icon::Export, "Save the marked part…", Weight::Plain).explained(&hints::SAVE_MARKED).clicked()
        {
            done = save_marked(panel);
        }
        if labeled_button(ui, Icon::Import, "Put a file in here…", Weight::Plain).explained(&hints::PUT_FILE).clicked()
        {
            done = put_file(panel);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if labeled_button(ui, Icon::Import, "Apply a patch…", Weight::Plain).explained(&hints::APPLY_PATCH).clicked()
            && let Some(path) = rfd::FileDialog::new().set_title("Apply a patch").add_filter("Patches", &["bps", "vcdiff", "xdelta", "xdelta3", "xd3", "ips", "ips32", "1337"]).pick_file()
        {
            done = panel.apply_patch(&path);
        }
        let has_changes = panel.has_unwritten();
        ui.add_enabled_ui(has_changes, |ui| {
            let why_not = if has_changes { "" } else { "Nothing is changed yet." };
            if labeled_button(ui, Icon::Export, "Write the changes as a patch…", Weight::Plain).explained(hints::WRITE_PATCH.refused(why_not)).clicked()
                && let Some(path) = rfd::FileDialog::new().set_title("Write the changes as a patch").set_file_name("change.bps").add_filter("Patches", &["bps", "vcdiff", "ips", "ips32", "1337"]).save_file()
            {
                done = panel.write_patch(&path).map(drop);
            }
        });
    });
    return done;
}

fn copy_buttons(ui: &mut egui::Ui, panel: &BytesPanelState) -> Result<(), AppError>
{
    for (style, words) in STYLES
    {
        if ui.button(words).explained(hints::COPY_AS.named(words)).clicked()
        {
            let text = panel.marked_as(style)?;
            ui.ctx().copy_text(text);
            ui.close_menu();
        }
    }
    return Ok(());
}

fn save_marked(panel: &BytesPanelState) -> Result<(), AppError>
{
    let path = rfd::FileDialog::new().set_title("Save the marked part").set_file_name("part.bin").save_file();
    return path.map_or(Ok(()), |path| return panel.save_marked(&path).map(drop));
}

fn put_file(panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let path = rfd::FileDialog::new().set_title("Put a file in here").pick_file();
    return path.map_or(Ok(()), |path| return panel.put_file(&path).map(drop));
}

/// The menu of the bytes, which the right button opens. Says whether the side for changes is wanted.
pub(super) fn menu(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> (bool, Result<(), AppError>)
{
    let mut done = Ok(());
    ui.menu_button("Copy as", |ui| done = copy_buttons(ui, panel)).response.explained(&hints::COPY_AS);
    let is_wanted = ui.button("Change it…").explained(&hints::CHANGE).clicked();
    if ui.button("Save it to a file…").explained(&hints::SAVE_MARKED).clicked()
    {
        ui.close_menu();
        done = save_marked(panel);
    }
    if ui.button("Put a file in here…").explained(&hints::PUT_FILE).clicked()
    {
        ui.close_menu();
        done = put_file(panel);
    }
    if is_wanted
    {
        ui.close_menu();
    }
    return (is_wanted, done);
}
