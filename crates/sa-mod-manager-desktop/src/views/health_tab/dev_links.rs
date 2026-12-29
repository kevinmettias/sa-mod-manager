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

/// `3 changed, 1 removed`: what there is none of is left out.
fn changes_in_figures(counts: [usize; 3]) -> String
{
    let words = counts.into_iter().zip(["changed", "added", "removed"]).filter(|(count, _)| return *count > 0);
    return words.map(|(count, word)| return format!("{count} {word}")).collect::<Vec<_>>().join(", ");
}

/// What the kinds of linked folders are called here.
fn kind_in_words(kind: &str) -> String
{
    return match kind
    {
        "dev" => "Your folder".to_string(),
        "adopt" => "From the game".to_string(),
        other => other.to_string(),
    };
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
                    .hint_text(format!("Where in the game, as {loader_folder_example}/MyMod"))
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
                if labeled_button(ui, Icon::Reload, hints::health::REFRESH_LINK.name, Weight::Plain)
                    .explained(&hints::health::REFRESH_LINK)
                    .clicked()
                {
                    self.refresh_dev_package_now(&package.id);
                }
                let kind = kind_in_words(&package.kind.to_string());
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
                    "Nothing in it changed since its state was noted".to_string()
                }
                else
                {
                    format!("Since its state was noted: {}", changes_in_figures([drift.changed.len(), drift.added.len(), drift.removed.len()]))
                }).explained(hints::health::LINK_DRIFT.now(what_changed([&drift.changed, &drift.added, &drift.removed])));
            }
        }
    }
}
