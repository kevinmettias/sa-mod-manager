//! The per-profile skip_files editor.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::rules_in_words;
use super::super::page_parts::{fold_card, kept_line, told, text_field};
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::LAUNCH_ARGS_FIELD_WIDTH;

impl ManagerWindow
{

    /// Render the per-profile skip_files editor.
    pub(in crate::views) fn run_panel_skipped_files(&mut self, ui: &mut egui::Ui)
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
        let count = rules_in_words(skip_patterns.len(), "Files of the mods that are never copied");
        fold_card(Icon::Close, &hints::launch::SKIPPED_FILES, &count).show(ui, |ui| {
            told(ui, "A file that matches is left out of every launch of this profile. The mod keeps it.");
            let mut remove: Option<String> = None;
            for pattern in &skip_patterns
            {
                if kept_line(ui, pattern, None)
                {
                    remove = Some(pattern.clone());
                }
            }
            if let Some(pattern) = remove
            {
                self.remove_skip_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.skip_pattern)
                        .hint_text(format!(
                            "script.{} or {}/optional/*",
                            crate::declared_names::script_extensions()
                                .first()
                                .cloned()
                                .unwrap_or_else(|| return "ext".to_string()),
                            crate::declared_names::script_component_words()
                                .first()
                                .cloned()
                                .unwrap_or_else(|| return "scripts".to_string())
                        )),
                )
                .explained(&hints::launch::SKIPPED_FIELD);
                if ui.button("Skip file").explained(&hints::launch::SKIPPED_ADD).clicked()
                {
                    self.add_skip_pattern();
                }
            });
        });

    }
}
