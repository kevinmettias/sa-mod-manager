//! Working folders that take part in a profile where they lie, for somebody who makes a mod.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, told, text_field};
use super::{WIDE_FIELD_WIDTH, collect_local_packages};
use crate::theme::colors;

impl ManagerWindow
{
    pub(in crate::views) fn dev_links_panel(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_folder_example = categories
            .loader_folders()
            .folder()
            .map_or_else(|| return categories.loader_folders().label().to_lowercase(), str::to_string);
        ui.horizontal(|ui| {
            ui.add(
                text_field(&mut self.inputs.dev_link_target)
                    .hint_text(format!("target, e.g. {loader_folder_example}/MyMod"))
                    .desired_width(WIDE_FIELD_WIDTH),
            );
            if ui
                .button("Link folder…")
                .on_hover_text(
                    "Register a working folder as an in-place package in this profile; edits \
                     are copied on the next run",
                )
                .clicked()
            {
                self.link_dev_folder_from_ui();
            }
        });
        let profile = self.selected_profile.clone();
        let packages =
            collect_local_packages(&self.game_root(), &profile).unwrap_or_default();
        if packages.is_empty()
        {
            told(ui, "No folder is linked to this profile.");
        }
        for package in &packages
        {
            let place = package.target.as_deref().unwrap_or("the live folder");
            let about = format!("{}  →  {place}", package.source);
            let line = ListLine { icon: Icon::Folder, color: colors(ui).accent, title: &package.id, told: &about, is_chosen: false };
            let response = line.show(ui, |ui| {
                if labeled_button(ui, Icon::Remove, "Unlink", Weight::Plain)
                    .on_hover_text("Remove from every profile; package/config go to trash, source is kept")
                    .clicked()
                {
                    self.request_unlink_dev_package(&package.id);
                }
                if labeled_button(ui, Icon::Reload, "Refresh baseline", Weight::Plain)
                    .on_hover_text("Re-record this folder's counts/fingerprints after a deploy")
                    .clicked()
                {
                    self.refresh_dev_package_now(&package.id);
                }
                badge(ui, &package.kind.to_string(), colors(ui).muted);
            });
            response.on_hover_text(&about);
            if let Some(drift) = &package.drift
            {
                let unchanged = drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty();
                ui.weak(if unchanged
                {
                    "files unchanged since link".to_string()
                }
                else
                {
                    format!(
                        "drift: {} changed, {} added, {} removed",
                        drift.changed.len(),
                        drift.added.len(),
                        drift.removed.len()
                    )
                });
            }
        }
    }
}
