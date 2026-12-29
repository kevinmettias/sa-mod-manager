//! Beside the bytes: finding where a value is kept that is known in this file and in others.

use eframe::egui::{self, Label};
use super::super::super::window::BytesPanelState;
use super::super::hint::{Explained, Hint};
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::page_parts::{code_line_height, text_field, thousands, told};
use super::beside::{leading_line, mono};
use crate::byte_editing::values::{Endian, NumberKind};
use crate::live_memory::follow::Followed;
use crate::prelude::AppError;
use crate::theme;

const VALUE_WIDTH: f32 = 150.0;

fn kind_words(kind: NumberKind) -> &'static str
{
    return match kind
    {
        NumberKind::F32 | NumberKind::F64 => "real number",
        NumberKind::U8 | NumberKind::I8 => "one byte",
        NumberKind::I16 | NumberKind::U16 => "short number",
        NumberKind::I64 | NumberKind::U64 => "long number",
        _ => "whole number",
    };
}

/// What is said about a place in one line, without its name.
fn line_of(one: &Followed) -> String
{
    let mut words = vec![one.values.join(" \u{2192} "), kind_words(one.kind).to_string()];
    if one.factor > 1
    {
        words.push(format!("kept {} times as large", one.factor));
    }
    if one.endian == Endian::Big && one.kind.length() > 1
    {
        words.push("highest byte first".to_string());
    }
    if !one.is_from_end && one.places.iter().any(|place| return *place != one.at)
    {
        let elsewhere = one.places.iter().skip(1).map(|place| return format!("{place:X}")).collect::<Vec<_>>();
        words.push(format!("in the others at {}", elsewhere.join(" and ")));
    }
    if one.is_from_end
    {
        words.push("counted from the end".to_string());
    }
    return words.join(", ");
}

/// One file and what the value is in it. Says whether the file is to be left out again.
fn file_row(ui: &mut egui::Ui, name: &str, wish: &mut String, hint: &Hint, can_go: bool) -> bool
{
    return ui.horizontal(|ui| {
        ui.add(text_field(wish).hint_text("500, up, down").desired_width(VALUE_WIDTH)).explained(hint);
        let is_gone = can_go && icon_button(ui, Icon::Close, &hints::LEAVE_SAVE_OUT).clicked();
        ui.add(Label::new(theme::strong(ui, name, theme::SMALL_SIZE)).truncate());
        return is_gone;
    }).inner;
}

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_following();
    told(ui, "Take two saves or more, and say what the value was in each: the money, the hour, how much ammunition. Only the places remain that have all of it");
    let own = panel.open.as_ref().and_then(|open| return open.file.path().file_name()).unwrap_or_default().to_string_lossy().into_owned();
    file_row(ui, &format!("{own}, which is open"), &mut panel.following.here, &hints::FOLLOW_HERE, false);
    let mut gone = None;
    for (index, (path, wish)) in panel.following.others.iter_mut().enumerate()
    {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if file_row(ui, &name, wish, &hints::FOLLOW_THERE, true)
        {
            gone = Some(index);
        }
    }
    if let Some(index) = gone
    {
        panel.following.others.remove(index);
    }
    ui.horizontal_wrapped(|ui| {
        if labeled_button(ui, Icon::Plus, "Another save\u{2026}", Weight::Plain).explained(&hints::ADD_SAVE).clicked()
            && let Some(paths) = rfd::FileDialog::new().set_title("Other saves of the same game").pick_files()
        {
            panel.following.others.extend(paths.into_iter().map(|path| return (path, String::new())));
        }
        let why_not = panel.following.why_not();
        ui.add_enabled_ui(why_not.is_empty() && !panel.following.is_busy(), |ui| {
            if labeled_button(ui, Icon::Search, "Find its place", Weight::Main).explained(hints::FIND_PLACE.refused(why_not)).clicked()
            {
                done = panel.follow_value(ui.ctx());
            }
        });
        if panel.following.is_busy()
        {
            ui.spinner();
        }
    });
    let Some(found) = &panel.following.found else
    {
        return done;
    };
    if found.is_empty()
    {
        told(ui, "No place has this in all of them. The save may be packed, or keep the value in another way, such as rounded or as a share");
        return done;
    }
    ui.label(theme::muted(ui, format!("{} {}", thousands(found.len()), if found.len() == 1 { "place" } else { "places. A save can keep a value more than once; one more save with another value leaves fewer" })));
    let mut goes_to = None;
    let height = code_line_height(ui);
    egui::ScrollArea::vertical().id_salt("bytes_following").auto_shrink([false, false]).show_rows(ui, height, found.len(), |ui, shown| {
        for one in found.get(shown).unwrap_or_default()
        {
            let name = panel.field_at(one.at).map(|field| return format!("{}  ", field.path)).unwrap_or_default();
            if leading_line(ui, mono(format!("{:08X}  {name}{}", one.at, line_of(one))), &hints::A_FOLLOWED)
            {
                goes_to = Some((one.at, one.kind.length()));
            }
        }
    });
    if let Some((at, length)) = goes_to
    {
        panel.go_to(at, u64::try_from(length).unwrap_or(1));
    }
    return done;
}
