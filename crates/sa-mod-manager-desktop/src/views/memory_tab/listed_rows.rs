//! The list of equal records that a place of the game is in, as a table that goes on with the game.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{thousands, told};
use super::super::record_table::{Clicked, Fit, TableLook, chosen_cell, fitting, lengths_row, record_table};
use super::super::super::window::MemoryPanelState;
use crate::theme;

const TABLE_HEIGHT: f32 = 420.0;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut MemoryPanelState, can_change: bool)
{
    let Some(listed) = &mut panel.listed else
    {
        return;
    };
    let length = lengths_row(ui, &listed.lengths, Some(listed.list.length));
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, format!("{} records of {} bytes from {:X} on", thousands(usize::try_from(listed.list.count).unwrap_or(usize::MAX)), listed.list.length, listed.list.from)));
        ui.checkbox(&mut listed.shows_same, hints::LISTED_ALL.name).explained(&hints::LISTED_ALL);
    });
    let fit = fitting(ui);
    changing(ui, panel, can_change);
    if let Some(length) = length
    {
        panel.list_with_length(ui.ctx(), length);
    }
    match fit
    {
        Some(Fit::Begin(by)) => panel.fit_list(ui.ctx(), by, 0),
        Some(Fit::Rows(by)) => panel.fit_list(ui.ctx(), 0, by),
        None => {}
    }
    let Some(listed) = &mut panel.listed else
    {
        return;
    };
    let clicked = record_table(ui, &TableLook {
        id: "memory_rows",
        list: &listed.list,
        columns: &listed.columns(),
        source: &*listed.now,
        before: Some(&*listed.before),
        chosen: listed.chosen,
        record_hint: &hints::A_LISTED_RECORD,
        cell_hint: &hints::A_LISTED_CELL,
        height: Some(TABLE_HEIGHT),
    });
    match clicked
    {
        Some(Clicked::Record(at)) => panel.place = format!("{at:X}"),
        Some(Clicked::Cell(row, column)) =>
        {
            listed.chosen = Some((row, column.offset));
            panel.place = format!("{:X}", listed.list.place(row, &column));
        }
        None => {}
    }
}

/// The value of the chosen cell, to be typed over, and what else can be done with it.
fn changing(ui: &mut egui::Ui, panel: &mut MemoryPanelState, can_change: bool)
{
    let Some(listed) = &panel.listed else
    {
        return;
    };
    let Some((row, column)) = listed.chosen_cell() else
    {
        told(ui, "Click a value to change it");
        return;
    };
    let text = listed.list.cell(&*listed.now, row, &column);
    let said = listed.said.clone();
    let wish = chosen_cell(ui, &listed.list, (row, &column), &text);
    let mut done = Ok(());
    if let Some(typed) = wish.typed
    {
        done = panel.write_listed(&typed, false);
    }
    if let Some(kind) = wish.read_as
    {
        done = panel.read_listed_as(&kind);
    }
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(can_change, |ui| {
            let why_not = if can_change { "" } else { "The game may only be looked at now." };
            if labeled_button(ui, Icon::Copy, hints::LISTED_ALIKE.name, Weight::Plain).explained(hints::LISTED_ALIKE.refused(why_not)).clicked()
            {
                done = panel.write_listed(&text, true);
            }
        });
        if labeled_button(ui, Icon::Plus, hints::KEEP_LISTED.name, Weight::Plain).explained(&hints::KEEP_LISTED).clicked()
        {
            panel.keep_listed();
        }
    });
    panel.refused = done.err().or(panel.refused.take());
    if !said.is_empty()
    {
        ui.label(theme::muted(ui, said));
    }
}
