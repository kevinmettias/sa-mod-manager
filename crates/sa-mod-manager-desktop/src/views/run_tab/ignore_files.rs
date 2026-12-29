//! The ModLoader IgnoreFiles editor.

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

    /// The files that the profile hides from the loader.
    pub(in crate::views) fn ignore_patterns(&self) -> Vec<String>
    {
        let kept = self.state.selected_profile.as_ref().and_then(|profile| return profile.extra.get("ignore_files"));
        let patterns = kept.and_then(serde_json::Value::as_array).into_iter().flatten();
        return patterns.filter_map(serde_json::Value::as_str).map(str::to_string).collect();
    }

    /// Render the ModLoader IgnoreFiles editor.
    pub(in crate::views) fn run_panel_ignore_files(&mut self, ui: &mut egui::Ui)
    {
        let ignore_patterns = self.ignore_patterns();
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        let title = format!("Files hidden from {loader_label}");
        let count = rules_in_words(ignore_patterns.len(), "Files that stay in their folder and are not loaded");
        fold_card(Icon::EyeOff, hints::launch::HIDDEN_FILES.named(title), &count).keyed("ignored_files").show(ui, |ui| {
            told(ui, &format!("Written to the IgnoreFiles section of {loader_label}."));
            let mut remove: Option<String> = None;
            for pattern in &ignore_patterns
            {
                if kept_line(ui, pattern, None)
                {
                    remove = Some(pattern.clone());
                }
            }
            if let Some(pattern) = remove
            {
                self.remove_ignore_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.ignore_pattern)
                        .hint_text("file name or *.extension"),
                )
                .explained(&hints::launch::HIDDEN_FIELD);
                if ui.button("Ignore file").explained(&hints::launch::HIDDEN_ADD).clicked()
                {
                    self.add_ignore_pattern();
                }
            });
        });

    }
}
