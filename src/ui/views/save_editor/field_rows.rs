//! The Save Editor's field list: filtering, and one row per typed field (unsigned, signed or text).

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{SaveEditorRow, SaveEditorState};
use super::{SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, BTreeMap, SAVE_EDITOR_ADDRESS_WIDTH, FieldKind, save_editor_stage_value, SAVE_EDITOR_VALUE_WIDTH};

pub(in crate::ui::views) fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let signature = format!("{:?}|{}|{}", editor.block_filter, editor.only_editable, editor.search);
    if editor.filter_signature != signature
    {
        save_editor_refilter(editor, &signature);
    }
    let total = editor.filtered.len();
    ui.weak(format!("{total} fields"));
    egui::ScrollArea::vertical()
        .id_salt("save_editor_rows")
        .max_height(ui.available_height().max(SAVE_EDITOR_LIST_HEIGHT))
        .auto_shrink([false, false])
        .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, total, |ui, range| {
            for row_index in range
            {
                let Some(&index) = editor.filtered.get(row_index) else {
                    continue;
                };
                let row = editor
                    .loaded
                    .as_ref()
                    .and_then(|loaded| loaded.rows.get(index))
                    .cloned();
                if let Some(row) = row
                {
                    save_editor_row(ui, &row, &mut editor.edits);
                }
            }
        });
}

pub(in crate::ui::views) fn save_editor_refilter(editor: &mut SaveEditorState, signature: &str)
{
    let needle = editor.search.trim().to_lowercase();
    let block_filter = editor.block_filter;
    let mut filtered = Vec::new();
    if let Some(loaded) = editor.loaded.as_ref()
    {
        for (index, row) in loaded.rows.iter().enumerate()
        {
            if let Some(block) = block_filter
                && row.block != block
            {
                continue;
            }
            if editor.only_editable && !row.editable
            {
                continue;
            }
            if !needle.is_empty()
                && !row.address.to_lowercase().contains(&needle)
                && !row.note.to_lowercase().contains(&needle)
            {
                continue;
            }
            filtered.push(index);
        }
    }
    editor.filtered = filtered;
    editor.filter_signature = signature.to_string();
}

pub(in crate::ui::views) fn save_editor_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
)
{
    ui.horizontal(|ui| {
        let address = save_editor_cell(ui, SAVE_EDITOR_ADDRESS_WIDTH, egui::RichText::new(&row.address).monospace());
        if !row.details.is_empty()
        {
            address.on_hover_text(&row.details);
        }
        let effective = edits
            .get(&row.address)
            .cloned()
            .unwrap_or_else(|| row.value.clone());
        if !row.editable
        {
            save_editor_cell(ui, SAVE_EDITOR_VALUE_WIDTH, egui::RichText::new(&effective).monospace())
                .on_hover_text(&effective);
            save_editor_note(ui, row);
            return;
        }
        match row.kind
        {
            _ if row.text_input => save_editor_text_row(ui, row, edits, effective),
            FieldKind::Bool =>
            {
                save_editor_flag_row(ui, row, edits, &effective);
            }
            FieldKind::U8 | FieldKind::U16 | FieldKind::U32 =>
            {
                save_editor_unsigned_row(ui, row, edits, &effective);
            }
            FieldKind::I32 =>
            {
                save_editor_signed_row(ui, row, edits, &effective);
            }
            FieldKind::F32 | FieldKind::Text =>
            {
                save_editor_text_row(ui, row, edits, effective);
            }
        }
        save_editor_reset(ui, row, edits);
        save_editor_note(ui, row);
    });
}

/// A box to tick, as wide as the other values so that what follows lines up.
fn save_editor_flag_row(ui: &mut egui::Ui, row: &SaveEditorRow, edits: &mut BTreeMap<String, String>, effective: &str)
{
    let mut flag = effective == "true" || effective == "1";
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let size = egui::vec2(SAVE_EDITOR_VALUE_WIDTH, SAVE_EDITOR_ROW_HEIGHT);
    let is_changed = ui
        .allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_width(SAVE_EDITOR_VALUE_WIDTH);
            return ui.checkbox(&mut flag, "").changed();
        })
        .inner;
    if !is_changed
    {
        return;
    }
    // In the words of the save, so that going back leaves no edit behind.
    let value = match (row.value.as_str(), flag)
    {
        ("0" | "1", true) => "1",
        ("0" | "1", false) => "0",
        (_, true) => "true",
        (_, false) => "false",
    };
    save_editor_stage_value(edits, row, value);
}

/// Text in a column of its own width, cut short with dots when it is longer.
fn save_editor_cell(ui: &mut egui::Ui, width: f32, text: egui::RichText) -> egui::Response
{
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    return ui
        .allocate_ui_with_layout(egui::vec2(width, SAVE_EDITOR_ROW_HEIGHT), layout, |ui| {
            ui.set_min_width(width);
            return ui.add(egui::Label::new(text).truncate());
        })
        .inner;
}

fn save_editor_note(ui: &mut egui::Ui, row: &SaveEditorRow)
{
    if !row.note.is_empty()
    {
        ui.add(egui::Label::new(egui::RichText::new(&row.note).weak()).truncate()).on_hover_text(&row.details);
    }
}

/// The value the file holds, beside a changed field, and the way back to it.
fn save_editor_reset(ui: &mut egui::Ui, row: &SaveEditorRow, edits: &mut BTreeMap<String, String>)
{
    if !edits.contains_key(&row.address)
    {
        return;
    }
    if ui.small_button("reset").clicked()
    {
        edits.remove(&row.address);
    }
    ui.weak(format!("was {}", row.value));
}

pub(in crate::ui::views) fn save_editor_unsigned_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let max = match row.kind
    {
        FieldKind::U8 => u64::from(u8::MAX),
        FieldKind::U16 => u64::from(u16::MAX),
        _ => u64::from(u32::MAX),
    };
    let Ok(mut value) = effective.parse::<u64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(0..=max)
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

pub(in crate::ui::views) fn save_editor_signed_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let Ok(mut value) = effective.parse::<i64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(i64::from(i32::MIN)..=i64::from(i32::MAX))
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

pub(in crate::ui::views) fn save_editor_text_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    mut effective: String,
)
{
    let response = ui.add_sized(
        [SAVE_EDITOR_VALUE_WIDTH, SAVE_EDITOR_ROW_HEIGHT],
        egui::TextEdit::singleline(&mut effective),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &effective);
    }
}
