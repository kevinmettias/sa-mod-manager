//! The Save Editor controls above its list: what to list, a new address, and the presets.

use eframe::egui;
use crate::views::page_parts::picker;
use crate::views::switch::switch_line;
use super::super::cards::fold;
use super::super::super::window::ROW_HEIGHT;
use super::super::super::window::{SaveEditorRow, SaveEditorState, StagedEdits};
use super::save_bar::changes;
use super::value_check::unproven_notice;
use crate::capabilities::save_layout::FittedPreset;
use super::{SaveEditorAction, SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_PATH_WIDTH, SAVE_EDITOR_VALUE_WIDTH};

/// How tall the lists of groups and presets get before they scroll.
const CHOICES_HEIGHT: f32 = 420.0;

const NOTHING_LEFT: &str = "The save has all of it already, with the edits that are staged";

pub(in crate::views) fn save_editor_controls(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.search).hint_text("name or meaning"),
        );
        group_choice(ui, "save_editor_block_filter", &loaded.groups, &mut editor.block_filter);
        // The built-in editor can write every field it lists.
        if loaded.package.is_some()
        {
            switch_line(ui, &mut editor.only_editable, "Only editable");
        }
        switch_line(ui, &mut editor.only_changed, &format!("Changed only ({})", editor.edits.len()))
            .on_hover_text("List the edits that are not saved yet, with the value the save has");
    });
}

/// The group of fields to list, or all of them.
pub(super) fn group_choice(ui: &mut egui::Ui, id: &str, groups: &[(usize, String)], chosen: &mut Option<usize>)
{
    let everything = "All fields";
    let selected = chosen
        .and_then(|number| return groups.iter().find(|(candidate, _)| return *candidate == number))
        .map_or(everything, |(_, name)| return name.as_str());
    picker(id).height(CHOICES_HEIGHT).selected_text(selected).show_ui(ui, |ui| {
        ui.selectable_value(chosen, None, everything);
        for (number, name) in groups
        {
            ui.selectable_value(chosen, Some(*number), name);
        }
    });
}

pub(in crate::views) fn save_editor_new_address(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    if editor.loaded.as_ref().is_some_and(|loaded| return loaded.package.is_some())
    {
        return;
    }
    fold("An address that is not listed").show(ui, |ui| {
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
    });
}

/// The presets that fit this save, and what the chosen one still changes in it.
pub(in crate::views) fn save_editor_preset(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let Some(loaded) = editor.loaded.as_ref() else
    {
        return;
    };
    let presets = &loaded.presets;
    if presets.is_empty()
    {
        return;
    }
    let edits = &editor.edits;
    let left = |preset: &FittedPreset| return preset.changes(|address| return edits.get(address)).len();
    let chosen = editor.preset_choice.and_then(|index| return presets.get(index).map(|preset| return (index, preset)));
    ui.horizontal(|ui| {
        ui.label("Preset");
        picker("save_editor_preset")
            .width(SAVE_EDITOR_PATH_WIDTH)
            .height(CHOICES_HEIGHT)
            .selected_text(chosen.map_or("choose what to change", |(_, preset)| return preset.text.name.as_str()))
            .show_ui(ui, |ui| {
                for (index, preset) in presets.iter().enumerate()
                {
                    let name = egui::RichText::new(&preset.text.name);
                    let is_done = left(preset) == 0;
                    let label = ui.selectable_value(&mut editor.preset_choice, Some(index), if is_done { name.weak() } else { name });
                    let label = label.on_hover_text(&preset.text.description);
                    if is_done
                    {
                        label.on_hover_text(NOTHING_LEFT);
                    }
                }
            });
        let count = chosen.map(|(_, preset)| return left(preset));
        let label = match count
        {
            None => "Stage".to_string(),
            Some(0) => "Nothing to change".to_string(),
            Some(count) => format!("Stage {}", changes(count)),
        };
        let stage = ui.add_enabled(count.is_some_and(|count| return count > 0), egui::Button::new(label));
        let stage = stage.on_disabled_hover_text(if count.is_some() { NOTHING_LEFT } else { "Choose a preset first" });
        if stage.on_hover_text("Nothing is written until you save").clicked()
        {
            *action = chosen.map(|(index, _)| return SaveEditorAction::StagePreset(index));
        }
    });
    let Some((_, preset)) = chosen else
    {
        return;
    };
    ui.add(egui::Label::new(egui::RichText::new(&preset.text.description).weak()).wrap());
    let changes = preset.changes(|address| return edits.get(address));
    let unproven: Vec<String> =
        changes.iter().filter(|change| return change.is_unproven).map(|change| return change.address.to_string()).collect();
    if let Some(notice) = unproven_notice(&unproven)
    {
        ui.colored_label(ui.visuals().warn_fg_color, notice).on_hover_text(unproven.join("\n"));
    }
}

pub(in crate::views) fn save_editor_stage_value(edits: &mut StagedEdits, row: &SaveEditorRow, value: &str)
{
    edits.change(&row.address, (value != row.value).then(|| return value.to_string()));
}
