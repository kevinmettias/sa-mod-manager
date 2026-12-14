//! The preset remix panel: compare presets and take a single setting.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{PresetDifference, PresetValueAt, ANALYSIS_NOTES_MAX_HEIGHT, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

/// One preset difference as a single line: identity plus both values with
/// their source line numbers, `(absent)` where only one side has the setting.
pub(in crate::ui::views) fn preset_difference_label(setting: &PresetDifference) -> String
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

impl SanAndreasModUi
{

    /// Render the preset remix panel and apply a taken setting.
    pub(in crate::ui::views) fn run_panel_preset_remix(&mut self, ui: &mut egui::Ui)
    {
        let mut take_setting: Option<String> = None;
        ui.collapsing("Preset remix (settings from a losing provider)", |ui| {
            ui.weak(
                "Take chosen key=value settings from a losing provider's copy; they run                  as patches after the winner is written.",
            );
            ui.horizontal(|ui| {
                if ui
                    .button("Find configs")
                    .on_hover_text(
                        "List the profile's key=value configs (ReShade/ENB presets, ini/cfg) with setting counts",
                    )
                    .clicked()
                {
                    self.load_profile_configs();
                }
                if let Some(configs) = self.profile_panel.configs.as_ref()
                {
                    ui.weak(format!("{} config(s) listed", configs.len()));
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
                        for (target, providers, settings) in rows
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("use").clicked()
                                {
                                    self.inputs.preset.target = target.clone();
                                }
                                ui.monospace(format!(
                                    "{target} [{providers}] {settings} setting(s)"
                                ));
                            });
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.target)
                        .hint_text("game-relative config"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.from)
                        .hint_text("losing mod-id"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.only)
                        .hint_text("only: Section/Key, Key, Section/* (comma-separated)"),
                );
                if ui.button("Preview differences").clicked()
                {
                    self.preview_preset_difference();
                }
                if ui
                    .button("Mix into patches")
                    .on_hover_text(
                        "Record the chosen settings from the losing provider as profile patches",
                    )
                    .clicked()
                {
                    self.mix_preset_from_inputs();
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.plan)
                        .hint_text("recipe file (preset mix-plan JSON)"),
                );
                if ui
                    .button("Apply recipe")
                    .on_hover_text(
                        "Record every pick's settings from the recipe, in order (later picks win)",
                    )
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
                ));
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for setting in &difference.differences
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("Take").clicked()
                                {
                                    take_setting = Some(setting.identity.clone());
                                }
                                ui.monospace(preset_difference_label(setting));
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
