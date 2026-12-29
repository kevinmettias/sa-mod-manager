//! The Save Editor's Raw tab: read-only bytes with field colours, field tree,
//! search, numeric inspection and tooltips from the generic raw view.

use eframe::egui::{self, Color32};
use super::super::super::window::{RawSought, RawTreeLine, SaveEditorState};
use super::super::cards::{card_frame, overline};
use super::super::chips::Chip;
use super::super::hint::{Explained, Hint, Said};
use super::super::hints;
use super::super::icons::Icon;
use super::super::mod_tile::cut;
use super::super::page_parts::{left_label, notice_with};
use super::super::search_field::search_field;
use super::{SAVE_EDITOR_LIST_HEIGHT, certainty};
use crate::capabilities::raw_view::RawView;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::theme::{self, colors};

/// The height of one line of the field tree and of the byte list.
const RAW_ROW_HEIGHT: f32 = 20.0;

/// The room between two lines.
const RAW_ROW_GAP: f32 = 2.0;

const RAW_TREE_WIDTH: f32 = 330.0;

/// How far a nested field stands in.
const RAW_INDENT: f32 = 12.0;

const SEARCH_WIDTH: f32 = 300.0;

/// How many of the places that fit a search are named.
const SHOWN_HITS: usize = 24;

const NOTES_WIDTH: f32 = 420.0;
const NOTES_HEIGHT: f32 = 320.0;

/// The room of the words before the numbers.
const INSPECTOR_NAME: f32 = 110.0;

/// The kinds of number that begin at a byte, each with what it can hold.
const OF_ONE_BYTE: [[&str; 2]; 2] = [
    ["u8", "A whole number from 0 to 255, in one byte."],
    ["i8", "A whole number from -128 to 127, in one byte."],
];
const OF_SEVERAL_BYTES: [[&str; 2]; 5] = [
    ["u16", "A whole number from 0 to 65,535, in two bytes."],
    ["i16", "A whole number from -32,768 to 32,767, in two bytes."],
    ["u32", "A whole number from 0 to 4,294,967,295, in four bytes."],
    ["i32", "A whole number from -2,147,483,648 to 2,147,483,647, in four bytes."],
    ["f32", "A number with a point, in four bytes."],
];

/// How much of the colour of a field its bytes have for a ground.
const BYTE_GROUND: f32 = 0.34;

/// The same for the bytes of the chosen field.
const CHOSEN_GROUND: f32 = 0.78;

/// The colours of fields that no kind is told of, one after the other: equally
/// light, and far apart in hue from one to the next.
const FIELD_COLORS: [Color32; 7] = [
    Color32::from_rgb(92, 158, 255),
    Color32::from_rgb(240, 146, 84),
    Color32::from_rgb(86, 190, 140),
    Color32::from_rgb(222, 122, 190),
    Color32::from_rgb(196, 176, 74),
    Color32::from_rgb(160, 138, 246),
    Color32::from_rgb(74, 186, 204),
];

#[derive(Clone, Copy, Default)]
struct RawSelection
{
    field: Option<usize>,
    byte: Option<usize>,
    /// Which list goes to what was chosen elsewhere than in it.
    sought: RawSought,
    is_byte_clicked: bool,
}

pub(in crate::views) fn save_editor_raw_tab(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let Some(loaded) = editor.loaded.as_ref() else
    {
        return;
    };
    let view = &loaded.raw;
    let mut selection = RawSelection {
        field: editor.raw_selected_field,
        byte: editor.raw_selected_byte,
        sought: std::mem::take(&mut editor.raw_sought),
        is_byte_clicked: false,
    };
    ui.horizontal(|ui| {
        search_field(ui, &mut editor.raw_search, SEARCH_WIDTH, &hints::save_editor::SEARCH_BYTES);
        for (hint, lines) in [(&hints::save_editor::REGIONS, &loaded.regions), (&hints::save_editor::READER_SAYS, &loaded.notes)]
        {
            if !lines.is_empty()
            {
                // On a menu of its own: the bytes keep their room.
                let title = format!("{} ({})", hint.name, lines.len());
                let menu = ui.menu_button(title.as_str(), |ui| note_list(ui, hint.name, lines));
                menu.response.explained(hint.named(title));
            }
        }
    });
    let query = editor.raw_search.trim().to_string();
    if !query.is_empty()
    {
        render_search_hits(ui, view, &query, &mut selection);
    }
    if let Some(offset) = selection.byte
    {
        render_inspector(ui, view, offset, selection.field);
    }
    let room = ui.available_rect_before_wrap();
    let (fields, bytes) = room.split_left_right_at_x(room.left() + RAW_TREE_WIDTH);
    ui.allocate_rect(room, egui::Sense::hover());
    for (area, is_tree) in [(fields, true), (bytes.with_min_x(bytes.left() + 10.0), false)]
    {
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
        card_frame(&side).inner_margin(egui::Margin::same(8)).show(&mut side, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = RAW_ROW_GAP;
            // A line is never taller than the lists count with.
            ui.spacing_mut().interact_size.y = RAW_ROW_HEIGHT;
            overline(ui, if is_tree { &hints::save_editor::FIELD_TREE } else { &hints::save_editor::BYTE_LIST });
            ui.add_space(5.0);
            if is_tree
            {
                render_tree(ui, view, &loaded.raw_tree, &mut selection);
            }
            else
            {
                render_rows(ui, view, &mut selection);
            }
        });
    }
    editor.raw_selected_field = selection.field;
    editor.raw_selected_byte = selection.byte;
    // The fields are drawn before the bytes, so they follow a frame later.
    if selection.is_byte_clicked
    {
        editor.raw_sought.fields = true;
        ui.ctx().request_repaint();
    }
}

/// Lines that wrap inside a list of their own height.
fn note_list(ui: &mut egui::Ui, id: &str, lines: &[String])
{
    ui.set_width(NOTES_WIDTH);
    egui::ScrollArea::vertical().id_salt(id).max_height(NOTES_HEIGHT).show(ui, |ui| {
        for line in lines
        {
            ui.add(egui::Label::new(egui::RichText::new(line).size(theme::SMALL_SIZE)).wrap());
        }
    });
}

/// The chosen field, and what the bytes from `offset` on are as each kind of
/// number.
fn render_inspector(ui: &mut egui::Ui, view: &RawView, offset: usize, field: Option<usize>)
{
    let field = field.and_then(|index| return view.annotated.fields.get(index));
    let info = view.inspect_numeric(offset);
    let color = colors(ui).accent;
    notice_with(ui, Icon::Locate, color, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let title = field.map_or_else(|| return "No known field".to_string(), |field| return format!("{}  =  {}", field.path, value_text(&field.value)));
        let title = ui.add(egui::Label::new(theme::strong(ui, title, theme::BODY_SIZE)).truncate());
        title.explained(said_of_field(&hints::save_editor::CHOSEN_FIELD, field));
        let byte = hints::save_editor::BYTE_AT.named(format!("Byte {:#08x}", info.offset));
        inspector_line(ui, byte, OF_ONE_BYTE.into_iter().zip([said(info.u8), said(info.i8)]));
        for (hint, order) in [(&hints::save_editor::LOW_FIRST, &info.little), (&hints::save_editor::HIGH_FIRST, &info.big)]
        {
            let numbers = [said(order.u16), said(order.i16), said(order.u32), said(order.i32), order.f32.map_or_else(|| return "–".to_string(), decimal)];
            inspector_line(ui, hint, OF_SEVERAL_BYTES.into_iter().zip(numbers));
        }
    });
}

fn inspector_line<'a>(ui: &mut egui::Ui, name: impl Into<Said<'a>>, numbers: impl Iterator<Item = ([&'static str; 2], String)>)
{
    ui.horizontal(|ui| {
        left_label(ui, name, INSPECTOR_NAME);
        for ([kind, holds], number) in numbers
        {
            let sign = ui.label(theme::muted(ui, kind));
            let figure = ui.label(egui::RichText::new(number).monospace().size(theme::SMALL_SIZE));
            sign.union(figure).explained(hints::save_editor::NUMBER_KIND.named(kind).about(holds));
            ui.add_space(6.0);
        }
    });
}

/// A number with a point. One that is far too large or small to be meant so is
/// told by its power of ten, not by thirty zeros.
fn decimal(number: f32) -> String
{
    let size = number.abs();
    return if size > 0.0 && !(1e-4..1e9).contains(&size) { format!("{number:.3e}") } else { number.to_string() };
}

/// A number, or a dash where the save ends before it does.
fn said(number: Option<impl std::fmt::Display>) -> String
{
    return number.map_or_else(|| return "–".to_string(), |number| return number.to_string());
}

fn render_search_hits(
    ui: &mut egui::Ui,
    view: &RawView,
    query: &str,
    selection: &mut RawSelection,
)
{
    let hits = view.search(query);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let count = ui.label(theme::muted(ui, match hits.len()
        {
            0 => "Nothing fits".to_string(),
            count if count > SHOWN_HITS => format!("{count} fit, the first {SHOWN_HITS}:"),
            count => format!("{count} fit:"),
        }));
        count.explained(&hints::save_editor::HITS);
        for hit in hits.iter().take(SHOWN_HITS)
        {
            let label = hit.field_path.clone().unwrap_or_else(|| return format!("{:#x}", hit.offset));
            let said = hints::save_editor::HIT.named(label.as_str()).about(format!("It begins at byte {:#x}.", hit.offset));
            if Chip::new(&label, selection.byte == Some(hit.offset)).show(ui).explained(said).clicked()
            {
                selection.byte = Some(hit.offset);
                selection.sought = RawSought { fields: true, bytes: true };
                selection.field = hit
                    .field_path
                    .as_ref()
                    .and_then(|path| return view.annotated.fields.iter().position(|field| return field.path == *path));
            }
        }
    });
}

fn render_tree(
    ui: &mut egui::Ui,
    view: &RawView,
    lines: &[RawTreeLine],
    selection: &mut RawSelection,
)
{
    let height = ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT);
    let mut list = egui::ScrollArea::vertical().id_salt("save_editor_raw_fields").max_height(height).auto_shrink([false, true]);
    let chosen = selection.field.filter(|_| return selection.sought.fields);
    if let Some(line) = chosen.and_then(|index| return lines.iter().position(|line| return line.field == Some(index)))
    {
        list = list.vertical_scroll_offset(way_to_line(line, height));
    }
    list.show_rows(ui, RAW_ROW_HEIGHT, lines.len(), |ui, range| {
            for line in lines.get(range).unwrap_or_default()
            {
                ui.horizontal(|ui| {
                    ui.set_height(RAW_ROW_HEIGHT);
                    // cast: allow a field path is a handful of names deep
                    ui.add_space(line.depth as f32 * RAW_INDENT);
                    match line.field
                    {
                        Some(index) => render_leaf(ui, view, (index, &line.label), selection),
                        None =>
                        {
                            let title = theme::strong(ui, line.label.as_str(), theme::SMALL_SIZE);
                            let title = ui.add(egui::Label::new(title).truncate());
                            title.explained(hints::save_editor::TREE_GROUP.named(line.label.as_str()));
                        }
                    }
                });
            }
        });
}

fn render_leaf(ui: &mut egui::Ui, view: &RawView, leaf: (usize, &str), selection: &mut RawSelection)
{
    let (index, label) = leaf;
    let Some(field) = view.annotated.fields.get(index) else
    {
        return;
    };
    let style = view.style_at(field.offset);
    let color = field_color(&style.category, style.color, index);
    let area = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), RAW_ROW_HEIGHT));
    let response = ui.allocate_rect(area, egui::Sense::click()).explained(said_of_field(&hints::save_editor::TREE_FIELD, Some(field)));
    let is_chosen = selection.field == Some(index);
    let colors = colors(ui);
    if is_chosen || response.hovered()
    {
        let fill = if is_chosen { colors.chosen } else { colors.hovered };
        ui.painter().rect_filled(area, egui::CornerRadius::same(4), fill);
    }
    // The mark has the colour that the bytes of the field lie on.
    let mark = egui::Rect::from_center_size(egui::pos2(area.left() + 8.0, area.center().y), egui::Vec2::splat(8.0));
    ui.painter().rect_filled(mark, egui::CornerRadius::same(2), color);
    let words = format!("{label}  {}", value_text(&field.value));
    let words = cut(ui, &words, egui::FontId::proportional(theme::SMALL_SIZE), colors.text, area.width() - 22.0);
    let top = area.center().y - words.size().y / 2.0;
    ui.painter().galley(egui::pos2(area.left() + 18.0, top), words, colors.text);
    if response.clicked()
    {
        selection.field = Some(index);
        selection.byte = Some(field.offset);
        selection.sought.bytes = true;
    }
}

fn render_rows(ui: &mut egui::Ui, view: &RawView, selection: &mut RawSelection)
{
    let quiet = colors(ui).faint;
    let height = ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT);
    let mut list = egui::ScrollArea::both().id_salt("save_editor_raw_rows").max_height(height).auto_shrink([false, true]);
    if let Some(offset) = selection.byte.filter(|_| return selection.sought.bytes)
    {
        let row = view.rows.partition_point(|row| return row.offset <= offset).saturating_sub(1);
        list = list.vertical_scroll_offset(way_to_line(row, height));
    }
    list.show_rows(ui, RAW_ROW_HEIGHT, view.rows.len(), |ui, range| {
            for row_index in range
            {
                let Some(row) = view.rows.get(row_index) else
                {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let offset = ui.label(egui::RichText::new(format!("{:08x}", row.offset)).monospace().color(quiet));
                    offset.explained(&hints::save_editor::OFFSET);
                    ui.add_space(6.0);
                    for (index, byte) in row.bytes.iter().enumerate()
                    {
                        let cell = RawByteCell {
                            offset: row.offset.saturating_add(index),
                            byte: *byte,
                        };
                        render_byte(ui, view, cell, selection);
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&row.ascii).monospace().color(quiet)).explained(&hints::save_editor::LETTERS);
                });
            }
        });
}

/// How far a list of this height is to be scrolled for a line to stand a third
/// down in it.
fn way_to_line(line: usize, height: f32) -> f32
{
    // cast: allow a save has far fewer lines than a float counts exactly
    return (line as f32 * (RAW_ROW_HEIGHT + RAW_ROW_GAP) - height / 3.0).max(0.0);
}

/// The colour of a field: that of its kind, or one of its own where its kind is
/// not known.
fn field_color(kind: &str, color: (u8, u8, u8), index: usize) -> Color32
{
    if kind.is_empty()
    {
        let own = index.checked_rem(FIELD_COLORS.len()).and_then(|place| return FIELD_COLORS.get(place));
        return own.copied().unwrap_or(Color32::GRAY);
    }
    return Color32::from_rgb(color.0, color.1, color.2);
}

#[derive(Clone, Copy)]
struct RawByteCell
{
    offset: usize,
    byte: u8,
}

fn render_byte(
    ui: &mut egui::Ui,
    view: &RawView,
    cell: RawByteCell,
    selection: &mut RawSelection,
)
{
    let style = view.style_at(cell.offset);
    let colors = colors(ui);
    let is_chosen = selection.byte == Some(cell.offset);
    // Bytes of no known field stay on the ground of the list.
    let ground = style.field_index.map_or(colors.surface, |index| {
        let share = if selection.field == Some(index) { CHOSEN_GROUND } else { BYTE_GROUND };
        return theme::mixed(colors.surface, field_color(&style.category, style.color, index), share);
    });
    let (ground, ink) = if is_chosen { (colors.accent, colors.on_accent) } else { (ground, colors.text) };
    let rich = egui::RichText::new(format!("{:02x}", cell.byte)).monospace().color(ink).background_color(ground);
    let response = ui.add(egui::Label::new(rich).sense(egui::Sense::click()));
    if response.clicked()
    {
        selection.byte = Some(cell.offset);
        selection.field = style.field_index;
        selection.is_byte_clicked = true;
    }
    let field = style.field_index.and_then(|index| return view.annotated.fields.get(index));
    response.explained(said_of_field(&hints::save_editor::BYTE, field));
}

/// A hint with the field that the thing under the pointer belongs to: what is known
/// of it, and what the save has there.
fn said_of_field<'a>(hint: &'a Hint, field: Option<&'a AnnotatedField>) -> Said<'a>
{
    let Some(field) = field else
    {
        return hint.about("No known field has this place.");
    };
    let meaning = if field.description.is_empty() { String::new() } else { format!("{}\n", field.description) };
    let known = format!("{meaning}Kind {}, meaning {}", field.kind.name(), certainty(field.confidence));
    return hint.named(field.path.as_str()).about(known).now(value_text(&field.value));
}

fn value_text(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_chosen_line_comes_into_sight()
    {
        let pitch = RAW_ROW_HEIGHT + RAW_ROW_GAP;
        for line in [0_u16, 1, 9, 10_000]
        {
            let top = way_to_line(usize::from(line), 300.0);
            let at = f32::from(line) * pitch;
            assert!(top <= at && at + pitch <= top + 300.0, "line {line} at {at}, list from {top}");
        }
    }

    #[test]
    fn a_decimal_is_never_a_row_of_zeros()
    {
        for (number, told) in [(0.0, "0"), (2494.8364, "2494.8364"), (-0.5, "-0.5"), (8.212e-42, "8.212e-42"), (-1.106_804_6e23, "-1.107e23")]
        {
            assert_eq!(decimal(number), told);
        }
    }

    #[test]
    fn fields_next_to_each_other_are_told_apart()
    {
        let grey = (148, 148, 148);
        for index in 0..20_usize
        {
            assert_ne!(field_color("", grey, index), field_color("", grey, index.saturating_add(1)));
        }
        assert_eq!(field_color("money", (1, 2, 3), 0), field_color("money", (1, 2, 3), 9), "fields of one kind have its color");
    }
}
