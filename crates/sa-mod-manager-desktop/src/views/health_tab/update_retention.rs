//! How many earlier versions of a mod are kept.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::told;

pub(in crate::views) const MAX_KEPT_VERSIONS: usize = 50;

impl ManagerWindow
{
    pub(in crate::views) fn update_retention_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(hints::health::KEEP_VERSIONS.name).explained(&hints::health::KEEP_VERSIONS);
            ui.add(egui::DragValue::new(&mut self.update.keep_versions).range(0..=MAX_KEPT_VERSIONS)).explained(&hints::health::KEEP_VERSIONS);
            if labeled_button(ui, Icon::Search, hints::health::RETENTION_CHECK.name, Weight::Plain).explained(&hints::health::RETENTION_CHECK).clicked()
            {
                self.prune_updates(true);
            }
            if labeled_button(ui, Icon::Remove, hints::health::RETENTION_PRUNE.name, Weight::Plain).explained(&hints::health::RETENTION_PRUNE).clicked()
            {
                self.prune_updates(false);
            }
        });
        told(ui, "The version in use always stays. What goes lies in the trash, and can be put back from there until you empty it.");
    }
}
