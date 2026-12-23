//! The Save Editor controls that stage edits: typed values, a new address, presets, and the staged list.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::ROW_HEIGHT;
use super::super::super::san_andreas_mod_ui::{SaveEditorRow, SaveEditorState};
use super::{SaveEditorAction, SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_PATH_WIDTH, SAVE_EDITOR_VALUE_WIDTH, preset_list, BTreeMap};

pub(in crate::ui::views) fn save_editor_controls(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let blocks: Vec<(usize, String)> = editor
        .loaded
        .as_ref()
        .and_then(|loaded| return loaded.save.as_ref())
        .map(|save| {
            return save
                .blocks
                .iter()
                .map(|block| return (block.number, block.name.clone()))
                .collect::<Vec<(usize, String)>>();
        })
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.search).hint_text("address filter"),
        );
        let selected = match editor.block_filter
        {
            None => "All blocks".to_string(),
            Some(number) => blocks
                .iter()
                .find(|(candidate, _)| *candidate == number)
                .map(|(candidate, name)| format!("{candidate:2} {name}"))
                .unwrap_or_else(|| format!("block {number}")),
        };
        egui::ComboBox::from_id_salt("save_editor_block_filter")
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut editor.block_filter, None, "All blocks");
                for (number, name) in &blocks
                {
                    ui.selectable_value(
                        &mut editor.block_filter,
                        Some(*number),
                        format!("{number:2} {name}"),
                    );
                }
            });
    });
    ui.horizontal(|ui| {
        if ui.button("Apply in place (backup)").clicked()
        {
            *action = Some(SaveEditorAction::Apply);
        }
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.output_input).hint_text("derived output path (Save As)"),
        );
        if ui.button("Save As").clicked()
        {
            *action = Some(SaveEditorAction::SaveAs(editor.output_input.clone()));
        }
        if ui.button("Discard edits").clicked()
        {
            editor.edits.clear();
            editor.message = None;
            editor.error = None;
        }
    });
}

pub(in crate::ui::views) fn save_editor_staged(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if editor.edits.is_empty()
    {
        ui.label("No staged edits.");
        return;
    }
    ui.collapsing(format!("Staged changes ({})", editor.edits.len()), |ui| {
        for (address, value) in &editor.edits
        {
            let old = editor
                .loaded
                .as_ref()
                .and_then(|loaded| loaded.originals.get(address))
                .map(String::as_str)
                .unwrap_or("?");
            ui.monospace(format!("{address}: {old} -> {value}"));
        }
    });
}

pub(in crate::ui::views) fn save_editor_new_address(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    if editor.loaded.as_ref().is_some_and(|loaded| return loaded.package.is_some())
    {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Address");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_address)
                .hint_text("player_info.money or block.16.u32.0x148"),
        );
        ui.label("Value");
        ui.add_sized(
            [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_value),
        );
        if ui.button("Stage").clicked()
        {
            *action = Some(SaveEditorAction::StageAddress {
                address: editor.new_address.trim().to_string(),
                value: editor.new_value.trim().to_string(),
            });
        }
    });
}

pub(in crate::ui::views) fn save_editor_preset(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    if editor.loaded.as_ref().is_some_and(|loaded| return loaded.package.is_some())
    {
        return;
    }
    let presets = preset_list();
    let last = presets.len().saturating_sub(1);
    let choice = editor.preset_choice.min(last);
    let Some(selected) = presets.get(choice) else {
        return;
    };
    let selected_name = selected.name.clone();
    ui.horizontal(|ui| {
        ui.label("Preset");
        egui::ComboBox::from_id_salt("save_editor_preset")
            .selected_text(format!("{} — {}", selected.name, selected.description))
            .show_ui(ui, |ui| {
                for (index, preset) in presets.iter().enumerate()
                {
                    ui.selectable_value(
                        &mut editor.preset_choice,
                        index,
                        format!("{} — {}", preset.name, preset.description),
                    );
                }
            });
        if ui.button("Stage preset").clicked()
        {
            *action = Some(SaveEditorAction::StagePreset(selected_name));
        }
    });
}

pub(in crate::ui::views) fn save_editor_stage_value(
    edits: &mut BTreeMap<String, String>,
    row: &SaveEditorRow,
    value: &str,
)
{
    if value == row.value
    {
        edits.remove(&row.address);
    }
    else
    {
        edits.insert(row.address.clone(), value.to_string());
    }
}
