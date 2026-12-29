//! What stands above the list of the Save Editor: sets of edits, an address of
//! one's own, and what to list.

use eframe::egui::{self, Align, Layout};
use super::super::super::window::{SaveEditorState, SaveEditorTab};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_toggle, labeled_button};
use super::super::page_parts::{picker, text_field};
use super::super::search_field::search_field;
use super::super::switch::switch_line;
use super::save_bar::changes;
use super::value_check::unproven_notice;
use super::{SAVE_EDITOR_PRESET_WIDTH, SAVE_EDITOR_VALUE_WIDTH, SaveEditorAction};
use crate::capabilities::save_layout::FittedPreset;
use crate::theme::{self, colors};

/// How tall the lists of groups and presets get before they scroll.
const CHOICES_HEIGHT: f32 = 420.0;

const SEARCH_WIDTH: f32 = 260.0;
const GROUP_WIDTH: f32 = 150.0;

const NOTHING_LEFT: &str = "The save has all of it already, with the edits that are staged";

pub(in crate::views) fn save_editor_controls(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let Some(loaded) = &editor.loaded else
    {
        return;
    };
    ui.horizontal(|ui| {
        search_field(ui, &mut editor.search, SEARCH_WIDTH, &hints::save_editor::SEARCH_FIELDS);
        group_choice(ui, "save_editor_block_filter", &loaded.groups, &mut editor.block_filter);
        ui.add_space(4.0);
        // The built-in editor can write every field it lists.
        if loaded.package.is_some()
        {
            switch_line(ui, &mut editor.only_editable, "Only what can be changed").explained(&hints::save_editor::ONLY_EDITABLE);
            ui.add_space(4.0);
        }
        let changed = match editor.review.count
        {
            0 => "Only my changes".to_string(),
            count => format!("Only my changes ({count})"),
        };
        switch_line(ui, &mut editor.only_changed, &changed).explained(hints::save_editor::ONLY_CHANGED.named(changed.as_str()));
    });
}

/// The group of fields to list, or all of them.
pub(super) fn group_choice(ui: &mut egui::Ui, id: &str, groups: &[(usize, String)], chosen: &mut Option<usize>)
{
    let everything = "All fields";
    let selected = chosen
        .and_then(|number| return groups.iter().find(|(candidate, _)| return *candidate == number))
        .map_or(everything, |(_, name)| return name.as_str());
    let shown = picker(id).height(CHOICES_HEIGHT).width(GROUP_WIDTH).selected_text(selected).show_ui(ui, |ui| {
        ui.selectable_value(chosen, None, everything).explained(&hints::save_editor::GROUP_ALL);
        for (number, name) in groups
        {
            ui.selectable_value(chosen, Some(*number), name).explained(hints::save_editor::GROUP_ONE.named(name.trim()));
        }
    });
    shown.response.explained(hints::save_editor::GROUP.now(selected));
}

/// The fields for an address that the list does not have, once they are asked for.
pub(in crate::views) fn save_editor_new_address(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let is_offered = editor.loaded.as_ref().is_some_and(|loaded| return loaded.package.is_none());
    if !is_offered || !is_address_shown(ui)
    {
        return;
    }
    ui.horizontal(|ui| {
        let address = text_field(&mut editor.new_address).hint_text("An address, as player_info.money or block.16.u32.0x148");
        ui.add(address.desired_width(SAVE_EDITOR_PRESET_WIDTH)).explained(&hints::save_editor::ADDRESS);
        let value = ui.add(text_field(&mut editor.new_value).hint_text("Its value").desired_width(SAVE_EDITOR_VALUE_WIDTH));
        value.explained(&hints::save_editor::ADDRESS_VALUE);
        let is_filled = !editor.new_address.trim().is_empty();
        let why_not = if is_filled { "" } else { "No address is typed in yet" };
        let stage = ui.add_enabled_ui(is_filled, |ui| return labeled_button(ui, Icon::Plus, "Change it", Weight::Plain)).inner;
        if stage.explained(hints::save_editor::ADDRESS_STAGE.refused(why_not)).clicked()
        {
            *action = Some(SaveEditorAction::StageAddress {
                address: editor.new_address.trim().to_string(),
                value: editor.new_value.trim().to_string(),
            });
        }
    });
}

fn address_id() -> egui::Id
{
    return egui::Id::new("save_editor_address_shown");
}

fn is_address_shown(ui: &egui::Ui) -> bool
{
    return ui.data(|data| return data.get_temp(address_id())).unwrap_or(false);
}

/// The button that shows the fields for an address, at the end of the line.
fn address_toggle(ui: &mut egui::Ui)
{
    let is_shown = is_address_shown(ui);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if icon_toggle(ui, Icon::Locate, &hints::save_editor::SHOW_ADDRESS, is_shown).clicked()
        {
            ui.data_mut(|data| data.insert_temp(address_id(), !is_shown));
        }
    });
}

/// The sets of edits that fit this save, and what the chosen one still changes.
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
    let has_addresses = loaded.package.is_none();
    let (tab, named_search) = (editor.tab, &mut editor.named_search);
    let mut line_end = |ui: &mut egui::Ui| match tab
    {
        SaveEditorTab::Fields if has_addresses => address_toggle(ui),
        SaveEditorTab::Named =>
        {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                return search_field(ui, named_search, SEARCH_WIDTH, &hints::save_editor::SEARCH_PAGE);
            });
        }
        _ => {}
    };
    let presets = &loaded.presets;
    if presets.is_empty()
    {
        ui.horizontal(line_end);
        return;
    }
    let edits = &editor.edits;
    let left = |preset: &FittedPreset| return preset.changes(|address| return edits.get(address)).len();
    let chosen = editor.preset_choice.and_then(|index| return presets.get(index).map(|preset| return (index, preset)));
    ui.horizontal(|ui| {
        let shown = picker("save_editor_preset")
            .width(SAVE_EDITOR_PRESET_WIDTH)
            .height(CHOICES_HEIGHT)
            .selected_text(chosen.map_or("Change several fields at once…", |(_, preset)| return preset.text.name.as_str()))
            .show_ui(ui, |ui| {
                for (index, preset) in presets.iter().enumerate()
                {
                    let name = egui::RichText::new(&preset.text.name);
                    let is_done = left(preset) == 0;
                    let label = ui.selectable_value(&mut editor.preset_choice, Some(index), if is_done { name.weak() } else { name });
                    let said = hints::save_editor::PRESET.named(preset.text.name.as_str()).about(preset.text.description.as_str());
                    label.explained(said.refused(if is_done { NOTHING_LEFT } else { "" }));
                }
            });
        shown.response.explained(hints::save_editor::PRESETS.now(chosen.map_or("", |(_, preset)| return preset.text.name.as_str())));
        let count = chosen.map(|(_, preset)| return left(preset));
        let label = match count
        {
            None => "Make the changes".to_string(),
            Some(0) => "Nothing to change".to_string(),
            Some(count) => format!("Make {}", changes(count)),
        };
        let stage = ui.add_enabled_ui(count.is_some_and(|count| return count > 0), |ui| {
            return labeled_button(ui, Icon::Plus, &label, Weight::Plain);
        });
        let why_not = match count
        {
            None => "Choose what to change first",
            Some(0) => NOTHING_LEFT,
            Some(_) => "",
        };
        if stage.inner.explained(hints::save_editor::PRESET_MAKE.named(label.as_str()).refused(why_not)).clicked()
        {
            *action = chosen.map(|(index, _)| return SaveEditorAction::StagePreset(index));
        }
        line_end(ui);
    });
    let Some((_, preset)) = chosen else
    {
        return;
    };
    ui.add(egui::Label::new(theme::muted(ui, &preset.text.description)).wrap());
    let changes = preset.changes(|address| return edits.get(address));
    let unproven: Vec<String> =
        changes.iter().filter(|change| return change.is_unproven).map(|change| return change.address.to_string()).collect();
    if let Some(notice) = unproven_notice(&unproven)
    {
        let color = colors(ui).warning;
        let words = ui.add(egui::Label::new(egui::RichText::new(notice).size(theme::SMALL_SIZE).color(color)).wrap());
        words.explained(hints::save_editor::UNPROVEN.now(unproven.join("\n")));
    }
}
