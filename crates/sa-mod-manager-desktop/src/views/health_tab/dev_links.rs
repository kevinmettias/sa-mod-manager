//! Working folders that take part in a profile where they lie, for somebody who makes a mod.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, told, text_field};
use super::{WIDE_FIELD_WIDTH, collect_local_packages};
use crate::theme::colors;

/// So many files of a folder are named in a hint.
const NAMED_IN_HINT: usize = 8;

/// The first files that differ from what was noted, each with what became of it.
fn what_changed([changed, added, removed]: [&[String]; 3]) -> String
{
    let kinds = [("Changed", changed), ("Added", added), ("Removed", removed)];
    let files = kinds.into_iter().flat_map(|(word, files)| return files.iter().map(move |file| return format!("{word}: {file}")));
    return files.take(NAMED_IN_HINT).collect::<Vec<_>>().join("\n");
}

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
            ).explained(&hints::health::LINK_TARGET);
            let why_not = if self.inputs.dev_link_target.trim().is_empty() { "Type first where in the game folder it goes" } else { "" };
            if ui
                .button("Link folder…")
                .explained(hints::health::LINK_FOLDER.refused(why_not))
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
            let mut is_on_badge = false;
            let response = line.show(ui, |ui| {
                if labeled_button(ui, Icon::Remove, "Unlink", Weight::Plain)
                    .explained(&hints::health::UNLINK)
                    .clicked()
                {
                    self.request_unlink_dev_package(&package.id);
                }
                if labeled_button(ui, Icon::Reload, "Refresh baseline", Weight::Plain)
                    .explained(&hints::health::REFRESH_LINK)
                    .clicked()
                {
                    self.refresh_dev_package_now(&package.id);
                }
                let kind = package.kind.to_string();
                is_on_badge = badge(ui, &kind, colors(ui).muted).explained(hints::health::LINK_KIND.named(&kind)).contains_pointer();
            });
            // Of two hints for one place the first would never be seen.
            if !is_on_badge
            {
                response.explained(hints::health::LINK.named(&package.id).now(&about));
            }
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
                }).explained(hints::health::LINK_DRIFT.now(what_changed([&drift.changed, &drift.added, &drift.removed])));
            }
        }
    }
}
