//! How many earlier versions of a mod are kept.

use eframe::egui;
use super::super::super::window::ManagerWindow;

pub(in crate::views) const MAX_KEPT_VERSIONS: usize = 50;

impl ManagerWindow
{
    pub(in crate::views) fn update_retention_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.label("Keep versions per mod");
            ui.add(egui::DragValue::new(&mut self.update.keep_versions).range(0..=MAX_KEPT_VERSIONS));
            if ui
                .button("Check")
                .on_hover_text("Report what would be pruned; writes nothing")
                .clicked()
            {
                self.prune_updates(true);
            }
            if ui
                .button("Prune to trash")
                .on_hover_text(
                    "Move older captured versions and update plans/batches to the manager trash",
                )
                .clicked()
            {
                self.prune_updates(false);
            }
        });
        ui.weak(
            "Pruning is reversible with `trash restore`; the current version of each mod is \
             always kept.",
        );
    }
}
