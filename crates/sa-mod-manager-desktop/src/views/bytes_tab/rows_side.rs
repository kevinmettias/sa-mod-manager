//! Beside the bytes: the list of equal records that the cursor is in, as a table whose cells lead to their bytes and
//! can be typed over.

use eframe::egui;
use super::super::super::window::BytesPanelState;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{text_field, thousands, told};
use super::super::record_table::{Clicked, Fit, TableLook, chosen_cell, fitting, lengths_row, record_table};
use super::super::typed_value::typed_over;
use crate::byte_editing::records::Records;
use crate::prelude::AppError;
use crate::theme;

const KNOWN_HEIGHT: f32 = 420.0;
const NAME_WIDTH: f32 = 110.0;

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
    if let Some(length) = lengths_row(ui, &lengths, own)
    {
        return panel.find_rows(ui.ctx(), at, Some(length));
    }
    let Some(list) = found.list.clone() else
    {
        told(ui, "No list of equal records was found around that place. Try another place in it, not the first or the last record");
        return done;
    };
    // What a package says about a list is known, and what the person said can still be made better.
    let is_known = panel.rows.found.as_ref().and_then(|found| return found.known.as_deref()).is_some_and(|name| return !panel.is_own_list(name));
    let number = if list.has_count { ", as the number before them says" } else { "" };
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, format!("{} records from {:X} on{number}", thousands(usize::try_from(list.count).unwrap_or(usize::MAX)), list.from)));
        ui.checkbox(&mut panel.rows.shows_same, "All columns").explained(&hints::ALL_COLUMNS);
    });
    // Of a list that is known nothing has to be set right.
    match if is_known { None } else { fitting(ui) }
    {
        Some(Fit::Begin(by)) => panel.move_rows(by),
        Some(Fit::Rows(by)) => panel.stretch_rows(by),
        None => {}
    }
    let columns = panel.rows.columns();
    if columns.is_empty()
    {
        told(ui, "All records are the same");
        return done;
    }
    done = done.and(changing(ui, panel, &list));
    if !is_known
    {
        done = done.and(describing(ui, panel, &list));
    }
    let Some(open) = &panel.open else
    {
        return done;
    };
    let clicked = record_table(ui, &TableLook {
        id: "bytes_rows",
        list: &list,
        columns: &columns,
        source: &open.file.document,
        before: None,
        chosen: panel.chosen_cell().map(|(row, column)| return (row, column.offset)),
        record_hint: &hints::A_RECORD,
        cell_hint: &hints::A_CELL,
        height: None,
    });
    let wide = |length: usize| return u64::try_from(length).unwrap_or(1);
    match clicked
    {
        Some(Clicked::Record(at)) => panel.go_to(at, wide(list.length)),
        Some(Clicked::Cell(row, column)) => panel.go_to(list.place(row, &column), wide(column.length)),
        None => {}
    }
    return done;
}

/// The lists that the package has names for, to choose from.
fn known_lists(ui: &mut egui::Ui, panel: &mut BytesPanelState)
{
    let Some(open) = panel.open.as_ref().filter(|open| return !open.lists.is_empty()) else
    {
        return;
    };
    let known = panel.rows.found.as_ref().and_then(|found| return found.known.as_deref());
    let shown = known.unwrap_or("Known lists");
    let mut chosen = None;
    let picker = egui::ComboBox::from_id_salt("bytes_known_lists").selected_text(shown).height(KNOWN_HEIGHT).show_ui(ui, |ui| {
        for (index, list) in open.lists.iter().enumerate()
        {
            let words = format!("{}  \u{b7}  {}", list.name, thousands(usize::try_from(list.count).unwrap_or(usize::MAX)));
            if ui.selectable_label(Some(list.name.as_str()) == known, words).clicked()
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

/// What the person knows about the list: the name of the column, and one for the list as a whole.
fn describing(ui: &mut egui::Ui, panel: &mut BytesPanelState, list: &Records) -> Result<(), AppError>
{
    let mut done = Ok(());
    ui.horizontal_wrapped(|ui| {
        if let Some((_, column)) = panel.chosen_cell()
        {
            ui.label(theme::muted(ui, "Column:"));
            ui.scope(|ui| {
                ui.set_max_width(NAME_WIDTH);
                let named = list.name(&column).unwrap_or_default();
                if let Some(name) = typed_over(ui, "name", u64::try_from(column.offset).unwrap_or(0), named, &hints::COLUMN_NAME)
                {
                    panel.name_column(&name);
                }
            });
        }
        ui.label(theme::muted(ui, "List:"));
        ui.add(text_field(&mut panel.rows.name).hint_text("cars").desired_width(NAME_WIDTH)).explained(&hints::LIST_NAME);
        let why_not = if panel.rows.name.trim().is_empty() { "It has no name yet." } else { "" };
        ui.add_enabled_ui(why_not.is_empty(), |ui| {
            if labeled_button(ui, Icon::Check, hints::KEEP_LIST.name, Weight::Plain).explained(hints::KEEP_LIST.refused(why_not)).clicked()
            {
                done = panel.keep_list();
            }
        });
    });
    return done;
}

/// The value of the chosen cell, to be typed over, and the ways to change many at once.
fn changing(ui: &mut egui::Ui, panel: &mut BytesPanelState, list: &Records) -> Result<(), AppError>
{
    let mut done = Ok(());
    let chosen = panel.chosen_cell();
    let shown = chosen.zip(panel.open.as_ref()).map(|((row, column), open)| return (row, column, list.cell(&open.file.document, row, &column)));
    if let Some((row, column, text)) = shown
    {
        let wish = chosen_cell(ui, list, (row, &column), &text);
        if let Some(typed) = wish.typed
        {
            done = panel.write_cell(&typed);
        }
        if let Some(kind) = wish.read_as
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

