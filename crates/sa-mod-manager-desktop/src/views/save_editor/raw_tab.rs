//! The Save Editor's Raw tab: read-only bytes with field colours, field tree,
//! search, numeric inspection and tooltips from the generic raw view.

use eframe::egui;
use super::super::super::window::{RawTreeLine, SaveEditorState};
use super::super::cards::{card_frame, overline};
use super::super::chips::Chip;
use super::super::icons::Icon;
use super::super::mod_tile::cut;
use super::super::page_parts::{left_label, notice_with};
use super::super::search_field::search_field;
use super::SAVE_EDITOR_LIST_HEIGHT;
use crate::capabilities::raw_view::RawView;
use crate::capabilities::save_layout::annotated::AnnotatedField;
use crate::theme::{self, colors};

/// The height of one line of the field tree and of the byte list.
const RAW_ROW_HEIGHT: f32 = 18.0;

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

/// How much of the colour of a field its bytes have for a ground.
const BYTE_GROUND: f32 = 0.42;

#[derive(Clone, Copy, Default)]
struct RawSelection
{
    field: Option<usize>,
    byte: Option<usize>,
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
    };
    ui.horizontal(|ui| {
        search_field(ui, &mut editor.raw_search, SEARCH_WIDTH, ["Search the bytes", "A name, a value, or bytes as hexadecimal digits. Escape empties it"]);
        for (title, lines) in [("Regions", &loaded.regions), ("What the reader says", &loaded.notes)]
        {
            if !lines.is_empty()
            {
                // On a menu of its own: the bytes keep their room.
                ui.menu_button(format!("{title} ({})", lines.len()), |ui| note_list(ui, title, lines));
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
        render_inspector(ui, view, offset);
    }
    let room = ui.available_rect_before_wrap();
    let (fields, bytes) = room.split_left_right_at_x(room.left() + RAW_TREE_WIDTH);
    ui.allocate_rect(room, egui::Sense::hover());
    for (area, is_tree) in [(fields, true), (bytes.with_min_x(bytes.left() + 10.0), false)]
    {
        let mut side = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
        card_frame(&side).inner_margin(egui::Margin::same(8)).show(&mut side, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 4.0;
            overline(ui, if is_tree { "Fields" } else { "Bytes" });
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

/// What the bytes from `offset` on are as each kind of number.
fn render_inspector(ui: &mut egui::Ui, view: &RawView, offset: usize)
{
    let info = view.inspect_numeric(offset);
    let color = colors(ui).accent;
    notice_with(ui, Icon::Locate, color, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        inspector_line(ui, &format!("Byte {:#08x}", info.offset), &[("u8", said(info.u8)), ("i8", said(info.i8))]);
        for (name, order) in [("Low byte first", &info.little), ("High byte first", &info.big)]
        {
            let numbers = [("u16", said(order.u16)), ("i16", said(order.i16)), ("u32", said(order.u32)), ("i32", said(order.i32)), ("f32", said(order.f32))];
            inspector_line(ui, name, &numbers);
        }
    });
}

fn inspector_line(ui: &mut egui::Ui, name: &str, numbers: &[(&str, String)])
{
    ui.horizontal(|ui| {
        left_label(ui, name, INSPECTOR_NAME);
        for (kind, number) in numbers
        {
            ui.label(theme::muted(ui, *kind));
            ui.label(egui::RichText::new(number).monospace().size(theme::SMALL_SIZE));
            ui.add_space(6.0);
        }
    });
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
        ui.label(theme::muted(ui, match hits.len()
        {
            0 => "Nothing fits".to_string(),
            count if count > SHOWN_HITS => format!("{count} fit, the first {SHOWN_HITS}:"),
            count => format!("{count} fit:"),
        }));
        for hit in hits.iter().take(SHOWN_HITS)
        {
            let label = hit.field_path.clone().unwrap_or_else(|| return format!("{:#x}", hit.offset));
            if Chip::new(&label, selection.byte == Some(hit.offset)).show(ui).clicked()
            {
                selection.byte = Some(hit.offset);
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
    egui::ScrollArea::vertical()
        .id_salt("save_editor_raw_fields")
        .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
        .auto_shrink([false, true])
        .show_rows(ui, RAW_ROW_HEIGHT, lines.len(), |ui, range| {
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
                            ui.add(egui::Label::new(title).truncate());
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
    let color = egui::Color32::from_rgb(style.color.0, style.color.1, style.color.2);
    let area = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), RAW_ROW_HEIGHT));
    let response = ui.allocate_rect(area, egui::Sense::click()).on_hover_text(field_hint(field));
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
    }
}

fn render_rows(ui: &mut egui::Ui, view: &RawView, selection: &mut RawSelection)
{
    let quiet = colors(ui).faint;
    egui::ScrollArea::both()
        .id_salt("save_editor_raw_rows")
        .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
        .auto_shrink([false, true])
        .show_rows(ui, RAW_ROW_HEIGHT, view.rows.len(), |ui, range| {
            for row_index in range
            {
                let Some(row) = view.rows.get(row_index) else
                {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.label(egui::RichText::new(format!("{:08x}", row.offset)).monospace().color(quiet));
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
                    ui.label(egui::RichText::new(&row.ascii).monospace().color(quiet));
                });
            }
        });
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
    let color = egui::Color32::from_rgb(style.color.0, style.color.1, style.color.2);
    let colors = colors(ui);
    let is_chosen = selection.byte == Some(cell.offset);
    // Bytes of no known field stay on the ground of the list.
    let ground = if style.field_index.is_some() { theme::mixed(colors.surface, color, BYTE_GROUND) } else { colors.surface };
    let (ground, ink) = if is_chosen { (colors.accent, colors.on_accent) } else { (ground, colors.text) };
    let rich = egui::RichText::new(format!("{:02x}", cell.byte)).monospace().color(ink).background_color(ground);
    let response = ui.add(egui::Label::new(rich).sense(egui::Sense::click()));
    if response.clicked()
    {
        selection.byte = Some(cell.offset);
        selection.field = style.field_index;
    }
    if let Some(field) = style.field_index.and_then(|index| return view.annotated.fields.get(index))
    {
        response.on_hover_text(field_hint(field));
    }
}

/// All that is known of a field.
fn field_hint(field: &AnnotatedField) -> String
{
    let known = format!("{}\n{} of type {}", field.path, value_text(&field.value), field.kind.name());
    let meaning = if field.description.is_empty() { String::new() } else { format!("\n{}", field.description) };
    return format!("{known}{meaning}\nConfidence: {:?}", field.confidence);
}

fn value_text(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}
