//! The per-profile skip_files editor.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::LAUNCH_ARGS_FIELD_WIDTH;

impl SanAndreasModUi
{

    /// Render the per-profile skip_files editor.
    pub(in crate::ui::views) fn run_panel_skipped_files(&mut self, ui: &mut egui::Ui)
    {
        let skip_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("skip_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Files skipped in this profile", |ui| {
            let mut remove: Option<String> = None;
            for pattern in &skip_patterns
            {
                ui.horizontal(|ui| {
                    ui.monospace(pattern);
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_skip_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.skip_pattern)
                        .hint_text(format!(
                            "script.{} or {}/optional/*",
                            crate::constants::script_extensions()
                                .first()
                                .cloned()
                                .unwrap_or_else(|| return "ext".to_string()),
                            crate::constants::script_component_words()
                                .first()
                                .cloned()
                                .unwrap_or_else(|| return "scripts".to_string())
                        )),
                );
                if ui.button("Skip file").clicked()
                {
                    self.add_skip_pattern();
                }
            });
        });

    }
}
