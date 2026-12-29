//! Beside the bytes: the list of equal records that the cursor is in, as a table whose cells lead to their bytes and
//! can be typed over.

use eframe::egui::{self, Label, Sense, vec2};
use super::super::super::window::BytesPanelState;
use super::super::chips::choice;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::kinds::kind_picker;
use super::super::page_parts::{thousands, told};
use super::beside::{LINE_HEIGHT, mono, typed_over};
use crate::byte_editing::records::{Column, Records};
use crate::byte_editing::source::ByteSource;
use crate::prelude::AppError;
use crate::theme::{self, colors};

const LETTER_WIDTH: f32 = 7.6;
const PLACE_WIDTH: f32 = 72.0;
/// A cell shows no more letters than this.
const WIDEST: usize = 22;
const KNOWN_HEIGHT: f32 = 420.0;
/// So many rows say how wide a column has to be.
const MEASURED: u64 = 60;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_rows();
    told(ui, "Saves are full of lists: vehicles, weapons, people. Put the cursor into one, and it is shown as a table");
    let cursor = panel.cursor;
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!panel.rows.is_busy(), |ui| {
            if labeled_button(ui, Icon::Search, "Find the list here", Weight::Main).explained(&hints::FIND_ROWS).clicked()
            {
                done = panel.find_rows(ui.ctx(), cursor, None);
            }
        });
        if panel.rows.is_busy()
        {
            ui.spinner();
        }
        known_lists(ui, panel);
    });
    let Some(found) = &panel.rows.found else
    {
        return done;
    };
    let (at, own, lengths) = (found.at, found.list.as_ref().map(|list| return list.length), found.lengths.clone());
    let mut wanted = own;
    if !lengths.is_empty()
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(ui, "Bytes in a record:")).explained(&hints::RECORD_LENGTH);
            for length in &lengths
            {
                choice(ui, &mut wanted, Some(*length), &length.to_string(), None).explained(&hints::RECORD_LENGTH);
            }
        });
    }
    if wanted != own
    {
        return panel.find_rows(ui.ctx(), at, wanted);
    }
    let Some(list) = found.list.clone() else
    {
        told(ui, "No list of equal records was found around that place. Try another place in it, not the first or the last record");
        return done;
    };
    let is_known = !list.names.is_empty();
    let number = if list.has_count { ", as the number before them says" } else { "" };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, format!("{} records from {:X} on{number}", thousands(usize::try_from(list.count).unwrap_or(usize::MAX)), list.from)));
        ui.checkbox(&mut panel.rows.shows_same, "All columns").explained(&hints::ALL_COLUMNS);
    });
    // Of a list that is known nothing has to be set right.
    if !is_known
    {
        fitting(ui, panel);
    }
    let columns = panel.rows.columns();
    if columns.is_empty()
    {
        told(ui, "All records are the same");
        return done;
    }
    done = done.and(changing(ui, panel, &list));
    if let Some((at, length)) = table(ui, panel, &list, &columns)
    {
        panel.go_to(at, length);
    }
    return done;
}

/// Where the list begins and how long it is, to be set right by hand.
fn fitting(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, "Begins:")).explained(&hints::MOVE_ROWS);
        for (words, by) in [("\u{2212}4", -4), ("\u{2212}1", -1), ("+1", 1), ("+4", 4)]
        {
            if ui.button(words).explained(hints::MOVE_ROWS.named(words)).clicked()
            {
                panel.move_rows(by);
            }
        }
        ui.label(theme::muted(ui, "Rows:")).explained(&hints::STRETCH_ROWS);
        for (words, by) in [("\u{2212}1 ", -1), ("+1 ", 1), ("+10 ", 10)]
        {
            if ui.button(words).explained(hints::STRETCH_ROWS.named(words)).clicked()
            {
                panel.stretch_rows(by);
            }
        }
    });
}

/// The lists that the package has names for, to choose from.
fn known_lists(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    let Some(open) = panel.open.as_ref().filter(|open| return !open.lists.is_empty()) else
    {
        return;
    };
    let from = panel.rows.found.as_ref().and_then(|found| return found.list.as_ref()).filter(|list| return !list.names.is_empty()).map(|list| return list.from);
    let shown = open.lists.iter().find(|list| return Some(list.from) == from).map_or("Known lists", |list| return list.name.as_str());
    let mut chosen = None;
    let picker = egui::ComboBox::from_id_salt("bytes_known_lists").selected_text(shown).height(KNOWN_HEIGHT).show_ui(ui, |ui| {
        for (index, list) in open.lists.iter().enumerate()
        {
            let words = format!("{}  \u{b7}  {}", list.name, thousands(usize::try_from(list.count).unwrap_or(usize::MAX)));
            if ui.selectable_label(Some(list.from) == from, words).clicked()
            {
                chosen = Some(index);
            }
        }
    });
    picker.response.explained(&hints::KNOWN_LISTS);
    if let Some(index) = chosen
    {
        panel.show_known_list(index);
    }
}

/// The value of the chosen cell, to be typed over, and the ways to change many at once.
fn changing(ui: &mut egui::Ui, panel: &mut BytesPanelState, list: &Records) -> Result<(), AppError>
{
    let mut done = Ok(());
    let chosen = panel.chosen_cell();
    let shown = chosen.zip(panel.open.as_ref()).map(|((row, column), open)| return (row, column, list.cell(&open.file.document, row, &column)));
    if let Some((row, column, text)) = shown
    {
        let mut typed = None;
        let mut read_as = None;
        ui.horizontal(|ui| {
            let name = format!("Record {}, {}", row.saturating_add(1), title(list, &column));
            ui.label(theme::strong(ui, name, theme::SMALL_SIZE)).explained(hints::A_COLUMN.now(column.kind.id()));
            let mut kind = column.kind.id();
            kind_picker(ui, "bytes_column_kind", &mut kind, &hints::READ_COLUMN_AS);
            read_as = Some(kind).filter(|kind| return *kind != column.kind.id());
            typed = typed_over(ui, &column.kind.id(), list.place(row, &column), &text);
        });
        if let Some(typed) = typed
        {
            done = panel.write_cell(&typed);
        }
        if let Some(kind) = read_as
        {
            done = panel.read_column_as(&kind);
        }
    }
    else
    {
        told(ui, "Click a value to change it");
    }
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            let why_not = if chosen.is_some() { "" } else { "Click a value first." };
            if labeled_button(ui, Icon::Copy, "Same in all records", Weight::Plain).explained(hints::SAME_IN_ALL.refused(why_not)).clicked()
            {
                done = panel.write_column();
            }
        });
        let asked = |title: &str| return rfd::FileDialog::new().set_title(title).add_filter("Spreadsheets", &["csv"]);
        if labeled_button(ui, Icon::Export, "To a spreadsheet\u{2026}", Weight::Plain).explained(&hints::TO_SPREADSHEET).clicked()
            && let Some(path) = asked("Write the table out").set_file_name("records.csv").save_file()
        {
            done = panel.save_spreadsheet(&path);
        }
        if labeled_button(ui, Icon::Import, "From a spreadsheet\u{2026}", Weight::Plain).explained(&hints::FROM_SPREADSHEET).clicked()
            && let Some(path) = asked("Take over what was changed in a table").pick_file()
        {
            done = panel.take_spreadsheet(&path);
        }
    });
    if !panel.rows.said.is_empty()
    {
        ui.label(theme::muted(ui, panel.rows.said.clone()));
    }
    return done;
}

/// What a column is called, or how far it is from the beginning of a record.
fn title(list: &Records, column: &Column) -> String
{
    return list.name(column).map_or_else(|| return format!("+{:X}", column.offset), str::to_string);
}

fn cut(text: String) -> String
{
    return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST.saturating_sub(1)).collect::<String>()) } else { text };
}

/// Draw the table. Returns the cell that was clicked, as the place and the length of its bytes.
fn table(ui: &mut egui::Ui, panel: &BytesPanelState, list: &Records, columns: &[Column]) -> Option<(u64, u64)>
{
    let document: &dyn ByteSource = &panel.open.as_ref()?.file.document;
    let chosen = panel.chosen_cell();
    let widths: Vec<f32> = columns.iter().map(|column| {
        let letters = (0..list.count.min(MEASURED)).map(|row| return cut(list.cell(document, row, column)).chars().count()).max().unwrap_or(0);
        let letters = letters.max(cut(title(list, column)).chars().count());
        #[expect(clippy::cast_precision_loss, reason = "a few letters")]
        return letters.max(4) as f32 * LETTER_WIDTH + 10.0;
    }).collect();
    let size = |width: f32| return vec2(width, LINE_HEIGHT);
    let mut goes_to = None;
    let rows = usize::try_from(list.count).unwrap_or(0);
    egui::ScrollArea::both().id_salt("bytes_rows").auto_shrink([false, false]).show_rows(ui, LINE_HEIGHT, rows.saturating_add(1), |ui, shown| {
        for line in shown
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let Some(row) = line.checked_sub(1).and_then(|row| return u64::try_from(row).ok()) else
                {
                    ui.add_sized(size(PLACE_WIDTH), Label::new(mono(String::new())));
                    for (column, width) in columns.iter().zip(&widths)
                    {
                        let name = mono(cut(title(list, column))).color(colors(ui).muted);
                        ui.add_sized(size(*width), Label::new(name).truncate()).explained(hints::A_COLUMN.now(format!("{}, {} at +{:X}", title(list, column), column.kind.id(), column.offset)));
                    }
                    return;
                };
                let start = list.from.saturating_add(row.saturating_mul(u64::try_from(list.length).unwrap_or(0)));
                let place = mono(format!("{start:08X}")).color(colors(ui).muted);
                if ui.add_sized(size(PLACE_WIDTH), Label::new(place).sense(Sense::click())).explained(&hints::A_RECORD).clicked()
                {
                    goes_to = Some((start, u64::try_from(list.length).unwrap_or(1)));
                }
                for (column, width) in columns.iter().zip(&widths)
                {
                    let at = list.place(row, column);
                    let is_marked = chosen.is_some_and(|(chosen_row, chosen)| return chosen_row == row && chosen.offset == column.offset);
                    let text = mono(cut(list.cell(document, row, column)));
                    let text = if is_marked { text.color(colors(ui).accent).strong() } else { text };
                    if ui.add_sized(size(*width), Label::new(text).truncate().sense(Sense::click())).explained(&hints::A_CELL).clicked()
                    {
                        goes_to = Some((at, u64::try_from(column.length).unwrap_or(1)));
                    }
                }
            });
        }
    });
    return goes_to;
}
