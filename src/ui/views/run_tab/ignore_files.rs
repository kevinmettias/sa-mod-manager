//! The ModLoader IgnoreFiles editor.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::LAUNCH_ARGS_FIELD_WIDTH;

impl SanAndreasModUi
{

    /// Render the ModLoader IgnoreFiles editor.
    pub(in crate::ui::views) fn run_panel_ignore_files(&mut self, ui: &mut egui::Ui)
    {
        let ignore_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("ignore_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let loader_label = crate::model::ContentCategory::viewer_label(
            crate::model::ContentViewerKind::LoaderFolders,
            "Loader",
        );
        ui.collapsing(format!("Files hidden from {loader_label} (IgnoreFiles)"), |ui| {
            let mut remove: Option<String> = None;
            for pattern in &ignore_patterns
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
                self.remove_ignore_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.ignore_pattern)
                        .hint_text("weapon.dat or *.dff"),
                );
                if ui.button("Ignore file").clicked()
                {
                    self.add_ignore_pattern();
                }
            });
        });

    }
}
