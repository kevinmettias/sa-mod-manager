//! Beside the bytes: the list of equal records that the cursor is in, as a table whose cells lead to their bytes.

use eframe::egui::{self, Label, Sense, vec2};
use super::super::super::window::BytesPanelState;
use super::super::chips::choice;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{thousands, told};
use super::beside::{LINE_HEIGHT, mono};
use crate::byte_editing::records::{Column, Records};
use crate::byte_editing::source::ByteSource;
use crate::prelude::AppError;
use crate::theme::{self, colors};

const LETTER_WIDTH: f32 = 7.6;
const PLACE_WIDTH: f32 = 72.0;
/// A cell shows no more letters than this.
const WIDEST: usize = 22;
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
    let number = if list.has_count { ", as the number before them says" } else { "" };
    ui.label(theme::muted(ui, format!("{} records from {:X} on{number}", thousands(usize::try_from(list.count).unwrap_or(usize::MAX)), list.from)));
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
        ui.checkbox(&mut panel.rows.shows_same, "All columns").explained(&hints::ALL_COLUMNS);
    });
    let columns = panel.rows.columns();
    if columns.is_empty()
    {
        told(ui, "All records are the same");
        return done;
    }
    if let Some((at, length)) = table(ui, panel, &list, &columns)
    {
        panel.go_to(at, length);
    }
    return done;
}

fn cut(text: String) -> String
{
    return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST.saturating_sub(1)).collect::<String>()) } else { text };
}

/// Draw the table. Returns the cell that was clicked, as the place and the length of its bytes.
fn table(ui: &mut egui::Ui, panel: &BytesPanelState, list: &Records, columns: &[Column]) -> Option<(u64, u64)>
{
    let document: &dyn ByteSource = &panel.open.as_ref()?.file.document;
    let marked = panel.marked();
    let widths: Vec<f32> = columns.iter().map(|column| {
        let letters = (0..list.count.min(MEASURED)).map(|row| return cut(list.cell(document, row, column)).chars().count()).max().unwrap_or(0);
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
                        let name = mono(format!("+{:X}", column.offset)).color(colors(ui).muted);
                        ui.add_sized(size(*width), Label::new(name).truncate()).explained(hints::A_COLUMN.now(column.kind.id()));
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
                    let is_marked = at == marked.start && marked.end.saturating_sub(marked.start) == u64::try_from(column.length).unwrap_or(0);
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
