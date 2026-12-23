//! The per-file winner editor.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{BTreeSet, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

impl SanAndreasModUi
{

    /// Render the per-file winner editor.
    pub(in crate::ui::views) fn run_panel_winners(&mut self, ui: &mut egui::Ui)
    {
        let winners: Vec<(String, String)> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("winners"))
            .and_then(serde_json::Value::as_object)
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(pattern, winner)| {
                        winner.as_str().map(|winner| (pattern.clone(), winner.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Per-file winners", |ui| {
            let enabled_ids: BTreeSet<String> = self
                .state
                .selected_profile
                .as_ref()
                .map(|profile| {
                    profile
                        .mods
                        .iter()
                        .filter(|entry| entry.enabled)
                        .map(|entry| entry.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let mut remove: Option<String> = None;
            for (pattern, winner) in &winners
            {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{pattern} = {winner}"));
                    if !enabled_ids.iter().any(|id| id.eq_ignore_ascii_case(winner))
                    {
                        ui.colored_label(ui.visuals().warn_fg_color, "not enabled")
                            .on_hover_text(
                                "No enabled mod by this id copies the file, so preflight blocks \
                                 the run until the winner is enabled or cleared.",
                            );
                    }
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_file_winner(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_pattern)
                        .hint_text(format!(
                            "{}/Mod/file.dat",
                            crate::constants::loader_component_words()
                                .first()
                                .cloned()
                                .unwrap_or_else(|| return "loader".to_string())
                        )),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_mod)
                        .hint_text("mod-id"),
                );
                if ui.button("Set winner").clicked()
                {
                    self.add_file_winner();
                }
            });
        });

    }
}
