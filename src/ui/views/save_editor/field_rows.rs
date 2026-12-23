//! The Save Editor's field list: filtering, and one row per typed field (unsigned, signed or text).

use eframe::egui;
use super::super::super::san_andreas_mod_ui::ROW_HEIGHT;
use super::super::super::san_andreas_mod_ui::{SaveEditorRow, SaveEditorState};
use super::{SAVE_EDITOR_LIST_HEIGHT, SAVE_EDITOR_ROW_HEIGHT, BTreeMap, SAVE_EDITOR_ADDRESS_WIDTH, FieldKind, save_editor_stage_value, SAVE_EDITOR_VALUE_WIDTH};

pub(in crate::ui::views) fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let signature = format!("{:?}|{}", editor.block_filter, editor.search);
    if editor.filter_signature != signature
    {
        save_editor_refilter(editor, &signature);
    }
    let total = editor.filtered.len();
    ui.label(format!("{total} field(s)"));
    egui::ScrollArea::vertical()
        .id_salt("save_editor_rows")
        .max_height(SAVE_EDITOR_LIST_HEIGHT)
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
            if !needle.is_empty() && !row.address.to_lowercase().contains(&needle)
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
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_ROW_HEIGHT],
            egui::Label::new(egui::RichText::new(&row.address).monospace()).truncate(),
        );
        if let Some(metadata) = &row.metadata
        {
            ui.add(egui::Label::new(egui::RichText::new(metadata).weak().monospace()).truncate());
        }
        let effective = edits
            .get(&row.address)
            .cloned()
            .unwrap_or_else(|| row.value.clone());
        if !row.editable
        {
            ui.label(egui::RichText::new(&effective).monospace());
            return;
        }
        if row.text_input
        {
            save_editor_text_row(ui, row, edits, effective);
            if edits.contains_key(&row.address)
            {
                if ui.small_button("reset").clicked()
                {
                    edits.remove(&row.address);
                }
                ui.label(egui::RichText::new(&row.value).weak());
            }
            return;
        }
        match row.kind
        {
            FieldKind::Bool =>
            {
                let mut flag = effective == "true" || effective == "1";
                if ui.checkbox(&mut flag, "").changed()
                {
                    save_editor_stage_value(edits, row, &flag.to_string());
                }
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
        if edits.contains_key(&row.address)
        {
            if ui.small_button("reset").clicked()
            {
                edits.remove(&row.address);
            }
            ui.label(egui::RichText::new(&row.value).weak());
        }
    });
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
        [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
        egui::TextEdit::singleline(&mut effective),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &effective);
    }
}
