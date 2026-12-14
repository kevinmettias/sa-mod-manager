//! The Readme tab of the mod info window: declared incompatibilities and each readme's text.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn mod_details_readme_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let conflicts = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.readme_conflicts.clone())
            .unwrap_or_default();
        if !conflicts.is_empty()
        {
            ui.strong(format!(
                "Readme-declared incompatibilities ({})",
                conflicts.len()
            ));
            ui.weak(
                "Preflight warns when another enabled mod's name or id matches one of these lines.",
            );
            for conflict in &conflicts
            {
                ui.monospace(&conflict.text).on_hover_text(&conflict.evidence);
            }
            ui.separator();
        }
        let Some(details) = &self.mod_info else {
            return;
        };
        if details.readmes.is_empty()
        {
            ui.label("No readme files found in this mod.");
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (name, text) in &details.readmes
                {
                    egui::CollapsingHeader::new(name)
                        .id_salt(name)
                        .default_open(details.readmes.len() == 1)
                        .show(ui, |ui| {
                            ui.monospace(text);
                        });
                }
            });
    }
}
