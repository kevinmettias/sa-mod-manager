//! The mods that somebody put into the game folder by hand, and the way to make a
//! profile of them.

use eframe::egui;
use super::super::MEDIUM_FIELD_WIDTH;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{Figure, counted, fact_line, figure_tiles, fold_card, told, text_field};
use super::super::switch::switch_line;
use super::PERCENT_SCALE;
use crate::window::{ManagerWindow, ROW_HEIGHT};

impl ManagerWindow
{
    pub(super) fn modded_by_hand_card(&mut self, ui: &mut egui::Ui)
    {
        let state = match &self.adopt_report
        {
            None => "For a game that was modded by hand".to_string(),
            Some(report) => format!("{} found", counted(report.candidates.len(), "mod folder", "mod folders")),
        };
        fold_card(Icon::Search, "Mods that are already in the game folder", &state).keyed("adopt").show(ui, |ui| self.adopt_section(ui));
    }

    /// The mod folders somebody put into the game folder by hand, and the way to
    /// make a profile of them.
    fn adopt_section(&mut self, ui: &mut egui::Ui)
    {
        told(ui, "Lists the mod folders, loaders and changed files of the game folder without copying anything. A profile can then be made of them.");
        if labeled_button(ui, Icon::Search, "Discover installed mods", Weight::Plain)
            .on_hover_text("List detected mod folders, bootstrap files and direct changes without copying")
            .clicked()
        {
            self.refresh_adopt();
        }
        let Some(report) = &self.adopt_report else
        {
            return;
        };
        figure_tiles(ui, &[
            Figure::new("Mod folders", report.candidates.len()),
            Figure::new("Loader files", report.bootstrap.len()),
            Figure::new("Plugins at the root", report.root_plugins.len()),
            Figure::new("Changed files", report.direct_changes.len()),
        ]);
        for candidate in &report.candidates
        {
            let matched = match &candidate.matched_mod
            {
                Some(name) => format!("{name} ({:.0}% sure)", candidate.confidence * PERCENT_SCALE),
                None => "not in the library".to_string(),
            };
            fact_line(ui, &candidate.folder, &format!("{matched}  ·  {}", counted(candidate.files, "file", "files")));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.profiles.adopt).hint_text("name of the profile: adopted"),
            );
            switch_line(ui, &mut self.inputs.adopt_activate, "Activate");
            switch_line(ui, &mut self.inputs.adopt_merge, "Merge").on_hover_text(
                "Add missing folders to the named profile instead of requiring a new one \
                 (the CLI's `adopt --merge`)",
            );
            if labeled_button(ui, Icon::Plus, "Make a profile of them", Weight::Main)
                .on_hover_text(
                    "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                )
                .clicked()
            {
                self.adopt_installed_state();
            }
        });
    }
}
