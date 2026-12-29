//! A list of equal records as a table whose cells can be chosen and typed over, for the bytes of a file and for the
//! memory of the game.

use eframe::egui::{self, Label, RichText, Sense, vec2};
use super::chips::choice;
use super::hint::{Explained, Hint};
use super::hints::bytes as hints;
use super::kinds::kind_picker;
use super::typed_value::typed_over;
use crate::byte_editing::records::{Column, Records};
use crate::byte_editing::source::ByteSource;
use crate::theme::{self, colors};

const LINE_HEIGHT: f32 = 22.0;
const LETTER_WIDTH: f32 = 7.6;
/// A cell shows no more letters than this.
const WIDEST: usize = 22;
/// So many rows say how wide a column has to be.
const MEASURED: usize = 60;

/// What is to be drawn.
pub(super) struct TableLook<'t>
{
    pub(super) id: &'t str,
    pub(super) list: &'t Records,
    pub(super) columns: &'t [Column],
    pub(super) source: &'t dyn ByteSource,
    /// The same places a moment ago. What is different now stands out.
    pub(super) before: Option<&'t dyn ByteSource>,
    /// A row, and how far the column is from the beginning of a record.
    pub(super) chosen: Option<(u64, usize)>,
    pub(super) record_hint: &'static Hint,
    pub(super) cell_hint: &'static Hint,
    /// Without it the table takes the room there is.
    pub(super) height: Option<f32>,
}

pub(super) enum Clicked
{
    /// The row, where it begins.
    Record(u64),
    Cell(u64, Column),
}

/// How the list is to be set right.
pub(super) enum Fit
{
    /// It begins so many bytes later.
    Begin(i64),
    /// It has so many rows more.
    Rows(i64),
}

/// What is wished for the chosen cell.
#[derive(Default)]
pub(super) struct CellWish
{
    pub(super) typed: Option<String>,
    pub(super) read_as: Option<String>,
}

fn mono(text: String) -> RichText
{
    return RichText::new(text).monospace().size(theme::SMALL_SIZE);
}

/// What a column is called, or how far it is from the beginning of a record.
pub(super) fn title(list: &Records, column: &Column) -> String
{
    return list.name(column).map_or_else(|| return format!("+{:X}", column.offset), str::to_string);
}

fn cut(text: String) -> String
{
    return if text.chars().count() > WIDEST { format!("{}\u{2026}", text.chars().take(WIDEST.saturating_sub(1)).collect::<String>()) } else { text };
}

/// The lengths that a record can have. Returns another one when it was chosen.
pub(super) fn lengths_row(ui: &mut egui::Ui, lengths: &[usize], own: Option<usize>) -> Option<usize>
{
    let mut wanted = own;
    if !lengths.is_empty()
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted(ui, "Bytes in a record:")).explained(&hints::RECORD_LENGTH);
            for length in lengths
            {
                choice(ui, &mut wanted, Some(*length), &length.to_string(), None).explained(&hints::RECORD_LENGTH);
            }
        });
    }
    return wanted.filter(|_| return wanted != own);
}

/// Where the list begins and how long it is, to be set right by hand.
pub(super) fn fitting(ui: &mut egui::Ui) -> Option<Fit>
{
    let mut wanted = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(theme::muted(ui, "Begins:")).explained(&hints::MOVE_ROWS);
        for (words, by) in [("\u{2212}4", -4), ("\u{2212}1", -1), ("+1", 1), ("+4", 4)]
        {
            if ui.button(words).explained(hints::MOVE_ROWS.named(words)).clicked()
            {
                wanted = Some(Fit::Begin(by));
            }
        }
        ui.label(theme::muted(ui, "Rows:")).explained(&hints::STRETCH_ROWS);
        for (words, by) in [("\u{2212}1 ", -1), ("+1 ", 1), ("+10 ", 10)]
        {
            if ui.button(words).explained(hints::STRETCH_ROWS.named(words)).clicked()
            {
                wanted = Some(Fit::Rows(by));
            }
        }
    });
    return wanted;
}

/// The value of the chosen cell, to be typed over, and the kind that its column is read as.
pub(super) fn chosen_cell(ui: &mut egui::Ui, list: &Records, (row, column): (u64, &Column), text: &str) -> CellWish
{
    let mut wish = CellWish::default();
    ui.horizontal(|ui| {
        let name = format!("Record {}, {}", row.saturating_add(1), title(list, column));
        let own = column.kind.id();
        ui.label(theme::strong(ui, name, theme::SMALL_SIZE)).explained(hints::A_COLUMN.now(&own));
        let mut kind = own.clone();
        kind_picker(ui, "column_kind", &mut kind, &hints::READ_COLUMN_AS);
        wish.read_as = Some(kind).filter(|kind| return *kind != own);
        wish.typed = typed_over(ui, &own, list.place(row, column), text, hints::VALUE_HERE.named(&own));
    });
    return wish;
}

/// A column of any table: what stands above it, and what is said of it.
pub(super) struct Head
{
    pub(super) title: String,
    pub(super) told: String,
}

/// A table of cells, whatever they are read from.
pub(super) struct CellTable<'t>
{
    pub(super) id: &'t str,
    pub(super) heads: &'t [Head],
    pub(super) rows: usize,
    /// What a row is called.
    pub(super) name_of_row: &'t dyn Fn(usize) -> String,
    /// What a cell says, and whether it has just changed.
    pub(super) cell: &'t dyn Fn(usize, usize) -> (String, bool),
    pub(super) chosen: Option<(usize, usize)>,
    pub(super) row_hint: &'static Hint,
    pub(super) cell_hint: &'static Hint,
    /// Without it the table takes the room there is.
    pub(super) height: Option<f32>,
}

pub(super) enum ClickedCell
{
    Row(usize),
    Cell(usize, usize),
}

/// Draw a table of cells. Returns what was clicked in it.
pub(super) fn cell_table(ui: &mut egui::Ui, table: &CellTable<'_>) -> Option<ClickedCell>
{
    let measured = table.rows.min(MEASURED);
    #[expect(clippy::cast_precision_loss, reason = "a few letters")]
    let width_of = |letters: usize| return letters as f32 * LETTER_WIDTH + 10.0;
    let widest = |letters: &dyn Fn(usize) -> usize| return (0..measured).map(letters).max().unwrap_or(0);
    let name_width = width_of(widest(&|row| return (table.name_of_row)(row).chars().count()));
    let widths: Vec<f32> = table.heads.iter().enumerate().map(|(column, head)| {
        let letters = widest(&|row| return cut((table.cell)(row, column).0).chars().count());
        return width_of(letters.max(cut(head.title.clone()).chars().count()).max(4));
    }).collect();
    let size = |width: f32| return vec2(width, LINE_HEIGHT);
    let mut clicked = None;
    let area = egui::ScrollArea::both().id_salt(table.id).auto_shrink([false, table.height.is_some()]);
    // A page that scrolls itself would leave it no more than two lines.
    let area = if let Some(height) = table.height { area.max_height(height).min_scrolled_height(height) } else { area };
    area.show_rows(ui, LINE_HEIGHT, table.rows.saturating_add(1), |ui, shown| {
        for line in shown
        {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let Some(row) = line.checked_sub(1) else
                {
                    ui.add_sized(size(name_width), Label::new(mono(String::new())));
                    for (head, width) in table.heads.iter().zip(&widths)
                    {
                        let name = mono(cut(head.title.clone())).color(colors(ui).muted);
                        ui.add_sized(size(*width), Label::new(name).truncate()).explained(hints::A_COLUMN.now(&head.told));
                    }
                    return;
                };
                let name = mono((table.name_of_row)(row)).color(colors(ui).muted);
                if ui.add_sized(size(name_width), Label::new(name).sense(Sense::click())).explained(table.row_hint).clicked()
                {
                    clicked = Some(ClickedCell::Row(row));
                }
                for (column, width) in widths.iter().enumerate()
                {
                    let (value, has_changed) = (table.cell)(row, column);
                    let text = mono(cut(value));
                    let text = if table.chosen == Some((row, column)) { text.color(colors(ui).accent).strong() } else if has_changed { text.color(colors(ui).warning) } else { text };
                    if ui.add_sized(size(*width), Label::new(text).truncate().sense(Sense::click())).explained(table.cell_hint).clicked()
                    {
                        clicked = Some(ClickedCell::Cell(row, column));
                    }
                }
            });
        }
    });
    return clicked;
}

/// Draw a list of equal records. Returns what was clicked in it.
pub(super) fn record_table(ui: &mut egui::Ui, look: &TableLook<'_>) -> Option<Clicked>
{
    let TableLook { list, columns, source, .. } = *look;
    let heads: Vec<Head> = columns.iter().map(|column| {
        return Head { title: title(list, column), told: format!("{}, {} at +{:X}", title(list, column), column.kind.id(), column.offset) };
    }).collect();
    let wide = |row: usize| return u64::try_from(row).unwrap_or(u64::MAX);
    let start = |row: usize| return list.from.saturating_add(wide(row).saturating_mul(u64::try_from(list.length).unwrap_or(0)));
    let cell = |row: usize, column: usize| {
        let Some(column) = columns.get(column) else
        {
            return (String::new(), false);
        };
        let value = list.cell(source, wide(row), column);
        let has_changed = look.before.is_some_and(|before| return list.cell(before, wide(row), column) != value);
        return (value, has_changed);
    };
    let chosen = look.chosen.and_then(|(row, offset)| return Some((usize::try_from(row).ok()?, columns.iter().position(|column| return column.offset == offset)?)));
    let clicked = cell_table(ui, &CellTable {
        id: look.id,
        heads: &heads,
        rows: usize::try_from(list.count).unwrap_or(0),
        name_of_row: &|row| return format!("{:08X}", start(row)),
        cell: &cell,
        chosen,
        row_hint: look.record_hint,
        cell_hint: look.cell_hint,
        height: look.height,
    });
    return match clicked?
    {
        ClickedCell::Row(row) => Some(Clicked::Record(start(row))),
        ClickedCell::Cell(row, column) => columns.get(column).map(|column| return Clicked::Cell(wide(row), *column)),
    };
}
