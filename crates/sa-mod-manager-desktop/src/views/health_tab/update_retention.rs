//! How many earlier versions of a mod are kept.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;

pub(in crate::views) const MAX_KEPT_VERSIONS: usize = 50;

impl ManagerWindow
{
    pub(in crate::views) fn update_retention_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.label(hints::health::KEEP_VERSIONS.name).explained(&hints::health::KEEP_VERSIONS);
            ui.add(egui::DragValue::new(&mut self.update.keep_versions).range(0..=MAX_KEPT_VERSIONS)).explained(&hints::health::KEEP_VERSIONS);
            if ui
                .button("Check")
                .explained(&hints::health::RETENTION_CHECK)
                .clicked()
            {
                self.prune_updates(true);
            }
            if ui
                .button("Prune to trash")
                .explained(&hints::health::RETENTION_PRUNE)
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
