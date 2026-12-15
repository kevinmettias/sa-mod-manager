//! The Save Editor's Raw tab: read-only bytes with field colours, field tree,
//! search, numeric inspection and tooltips from the generic raw view.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SaveEditorState;
use crate::capabilities::raw_view::{RawFieldNode, RawView};

#[derive(Clone, Copy, Default)]
struct RawSelection
{
    field: Option<usize>,
    byte: Option<usize>,
}

pub(in crate::ui::views) fn save_editor_raw_tab(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let Some(loaded) = editor.loaded.as_ref() else
    {
        ui.label("Open a save file to view its raw bytes.");
        return;
    };
    let view = &loaded.raw;
    let mut selection = RawSelection {
        field: editor.raw_selected_field,
        byte: editor.raw_selected_byte,
    };

    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [340.0, 22.0],
            egui::TextEdit::singleline(&mut editor.raw_search)
                .hint_text("path, stored value or hex bytes"),
        );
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
    let tree = view.field_tree();
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.strong("Fields");
            egui::ScrollArea::vertical()
                .id_salt("save_editor_raw_fields")
                .max_height(360.0)
                .show(ui, |ui| {
                    render_tree(ui, view, &tree, &mut selection);
                });
        });
        ui.separator();
        ui.vertical(|ui| {
            ui.strong("Raw bytes");
            render_rows(ui, view, &mut selection);
        });
    });
    editor.raw_selected_field = selection.field;
    editor.raw_selected_byte = selection.byte;
}

fn render_inspector(ui: &mut egui::Ui, view: &RawView, offset: usize)
{
    let info = view.inspect_numeric(offset);
    ui.monospace(format!(
        "byte {:#08x}: u8={:?} i8={:?} le[u16={:?} i16={:?} u32={:?} i32={:?} f32={:?}] be[u16={:?} i16={:?} u32={:?} i32={:?} f32={:?}]",
        info.offset,
        info.u8,
        info.i8,
        info.little.u16,
        info.little.i16,
        info.little.u32,
        info.little.i32,
        info.little.f32,
        info.big.u16,
        info.big.i16,
        info.big.u32,
        info.big.i32,
        info.big.f32
    ));
}

fn render_search_hits(
    ui: &mut egui::Ui,
    view: &RawView,
    query: &str,
    selection: &mut RawSelection,
)
{
    let hits = view.search(query);
    ui.label(format!("{} hit(s)", hits.len()));
    ui.horizontal_wrapped(|ui| {
        for hit in hits.iter().take(24)
        {
            let label = hit
                .field_path
                .clone()
                .unwrap_or_else(|| format!("{:#x}", hit.offset));
            if ui.small_button(label).clicked()
            {
                selection.byte = Some(hit.offset);
                selection.field = hit
                    .field_path
                    .as_ref()
                    .and_then(|path| view.annotated.fields.iter().position(|field| field.path == *path));
            }
        }
    });
}

fn render_tree(
    ui: &mut egui::Ui,
    view: &RawView,
    nodes: &[RawFieldNode],
    selection: &mut RawSelection,
)
{
    for node in nodes
    {
        if let Some(index) = node.field_index
        {
            render_leaf(ui, view, index, selection);
        }
        else
        {
            ui.label(egui::RichText::new(&node.label).strong().monospace());
        }
        if !node.children.is_empty()
        {
            ui.indent(node.label.clone(), |ui| {
                render_tree(ui, view, &node.children, selection);
            });
        }
    }
}

fn render_leaf(ui: &mut egui::Ui, view: &RawView, index: usize, selection: &mut RawSelection)
{
    let Some(field) = view.annotated.fields.get(index) else
    {
        return;
    };
    let style = view.style_at(field.offset);
    let color = egui::Color32::from_rgb(style.color.0, style.color.1, style.color.2);
    let text = format!("{} = {}", field.path, value_text(&field.value));
    let selected = selection.field == Some(index);
    let button = egui::Button::new(egui::RichText::new(text).monospace()).fill(color);
    let response = ui.add(button.selected(selected)).on_hover_text(format!(
        "{}\ntype {}\nvalue {}\n{}\nconfidence {:?}",
        field.path,
        field.kind.name(),
        value_text(&field.value),
        field.description,
        field.confidence
    ));
    if response.clicked()
    {
        selection.field = Some(index);
        selection.byte = Some(field.offset);
    }
}

fn render_rows(ui: &mut egui::Ui, view: &RawView, selection: &mut RawSelection)
{
    let row_height = 18.0;
    egui::ScrollArea::vertical()
        .id_salt("save_editor_raw_rows")
        .max_height(360.0)
        .show_rows(ui, row_height, view.rows.len(), |ui, range| {
            for row_index in range
            {
                let Some(row) = view.rows.get(row_index) else
                {
                    continue;
                };
                ui.horizontal(|ui| {
                    ui.monospace(format!("{:08x}", row.offset));
                    for (index, byte) in row.bytes.iter().enumerate()
                    {
                        let cell = RawByteCell {
                            offset: row.offset.saturating_add(index),
                            byte: *byte,
                        };
                        render_byte(ui, view, cell, selection);
                    }
                    ui.monospace(&row.ascii);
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
    let mut rich = egui::RichText::new(format!("{:02x}", cell.byte))
        .monospace()
        .background_color(color);
    if selection.byte == Some(cell.offset)
    {
        rich = rich.strong().underline();
    }
    let response = ui.add(egui::Label::new(rich).sense(egui::Sense::click()));
    if response.clicked()
    {
        selection.byte = Some(cell.offset);
        selection.field = style.field_index;
    }
    if let Some(field_index) = style.field_index
    {
        if let Some(field) = view.annotated.fields.get(field_index)
        {
            response.on_hover_text(format!(
                "{}\ntype {}\nvalue {}\n{}\nconfidence {:?}",
                field.path,
                field.kind.name(),
                value_text(&field.value),
                field.description,
                field.confidence
            ));
        }
    }
}

fn value_text(value: &serde_json::Value) -> String
{
    return match value
    {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    };
}
