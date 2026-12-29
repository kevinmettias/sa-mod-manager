//! The preset remix panel: compare presets and take a single setting.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{ListLine, fold_card, list_lines, told, text_field};
use crate::theme::colors;
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{PresetDifference, PresetValueAt, ANALYSIS_NOTES_MAX_HEIGHT, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

/// One preset difference as a single line: identity plus both values with
/// their source line numbers, `(absent)` where only one side has the setting.
pub(in crate::views) fn preset_difference_label(setting: &PresetDifference) -> String
{
    let value_label = |value: Option<&PresetValueAt>| match value
    {
        Some(value) => format!("{} (L{})", value.value, value.line),
        None => "(absent)".to_string(),
    };
    return format!(
        "{}: base {} / overlay {}",
        setting.identity,
        value_label(setting.base.as_ref()),
        value_label(setting.overlay.as_ref())
    );
}

impl ManagerWindow
{

    /// Render the preset remix panel and apply a taken setting.
    pub(in crate::views) fn run_panel_preset_remix(&mut self, ui: &mut egui::Ui)
    {
        let mut take_setting: Option<String> = None;
        fold_card(Icon::Sliders, &hints::launch::REMIX, "Take single settings from the copy of a mod that does not win").show(ui, |ui| {
            told(ui, "The chosen settings are kept as patches, which run after the winner's file is written.");
            ui.horizontal(|ui| {
                if ui
                    .button("Find configs")
                    .explained(&hints::launch::REMIX_FIND)
                    .clicked()
                {
                    self.load_profile_configs();
                }
                if let Some(configs) = self.profile_panel.configs.as_ref()
                {
                    ui.weak(format!("{} config(s) listed", configs.len())).explained(&hints::launch::REMIX_FOUND);
                }
            });
            if let Some(configs) = self.profile_panel.configs.as_ref()
            {
                let rows: Vec<(String, String, usize)> = configs
                    .iter()
                    .map(|config| {
                        (
                            config.target.clone(),
                            config.providers.join(", "),
                            config.settings,
                        )
                    })
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("preset_config_list")
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        list_lines(ui, |ui| {
                            for (target, providers, settings) in rows
                            {
                                let is_chosen = self.inputs.preset.target == target;
                                let about = format!("{settings} settings, from {providers}");
                                let line = ListLine { icon: Icon::Sliders, color: colors(ui).accent, title: &target, told: &about, is_chosen }.show(ui, |ui| {
                                    let why_not = if is_chosen { "This file is chosen already." } else { "" };
                                    let choose = ui.add_enabled(!is_chosen, egui::Button::new("Use")).explained(hints::launch::REMIX_USE.refused(why_not));
                                    if choose.clicked()
                                    {
                                        self.inputs.preset.target = target.clone();
                                    }
                                });
                                line.explained(hints::launch::REMIX_FILE_ROW.named(&target).about(&about));
                            }
                        });
                    });
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.preset.target)
                        .hint_text("game-relative config"),
                )
                .explained(&hints::launch::REMIX_FILE);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.preset.from)
                        .hint_text("losing mod-id"),
                )
                .explained(&hints::launch::REMIX_FROM);
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.preset.only)
                        .hint_text("only: Section/Key, Key, Section/* (comma-separated)"),
                )
                .explained(&hints::launch::REMIX_ONLY);
                if ui.button("Preview differences").explained(&hints::launch::REMIX_PREVIEW).clicked()
                {
                    self.preview_preset_difference();
                }
                if ui
                    .button("Mix into patches")
                    .explained(&hints::launch::REMIX_MIX)
                    .clicked()
                {
                    self.mix_preset_from_inputs();
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.preset.plan)
                        .hint_text("recipe file (preset mix-plan JSON)"),
                )
                .explained(&hints::launch::REMIX_RECIPE);
                if ui
                    .button("Apply recipe")
                    .explained(&hints::launch::REMIX_APPLY)
                    .clicked()
                {
                    self.mix_preset_from_recipe();
                }
            });
            if let Some(difference) = self.preset_diff.as_ref()
            {
                ui.separator();
                ui.monospace(format!(
                    "{}: winner {} / overlay {} ({} differing)",
                    difference.target,
                    difference.base_mod,
                    difference.overlay_mod,
                    difference.differences.len()
                ))
                .explained(&hints::launch::REMIX_COMPARED);
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for setting in &difference.differences
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("Take").explained(&hints::launch::REMIX_TAKE).clicked()
                                {
                                    take_setting = Some(setting.identity.clone());
                                }
                                ui.monospace(preset_difference_label(setting)).explained(hints::launch::REMIX_DIFFERENCE.named(&setting.identity));
                            });
                        }
                    });
            }
        });
        if let Some(identity) = take_setting
        {
            self.take_preset_setting(&identity);
        }

    }
}
