//! Profile lifecycle actions: set active, copy, rename and delete.

use eframe::egui;
use super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::hint::Explained;
use super::hints;
use super::{ProfileModActivation, COMPACT_FIELD_WIDTH};

/// Two compact fields side by side.
pub(super) const DOUBLE_WIDTH: f32 = 2.0;

impl ManagerWindow
{
    /// Profile lifecycle actions that were previously CLI-only: set-active,
    /// copy, rename, and delete.
    pub(super) fn profile_management_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                if ui.button("Set active").explained(&hints::profiles::SET_ACTIVE).clicked()
                {
                    self.set_active_selected_profile();
                }
                if ui.button("All off (vanilla)").explained(&hints::profiles::ALL_OFF).clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Disabled);
                }
                if ui.button("All on").explained(&hints::profiles::ALL_ON).clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Enabled);
                }
                if ui.button("Delete").explained(&hints::profiles::DELETE_PROFILE).clicked()
                {
                    self.request_delete_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Copy to").explained(&hints::profiles::COPY_TO);
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.copy),
                )
                .explained(&hints::profiles::COPY_TO);
                if ui.button("Copy").explained(&hints::profiles::COPY_PROFILE).clicked()
                {
                    self.copy_selected_profile();
                }
                ui.label("Rename to").explained(&hints::profiles::RENAME_TO);
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.rename),
                )
                .explained(&hints::profiles::RENAME_TO);
                if ui.button("Rename").explained(&hints::profiles::RENAME_PROFILE).clicked()
                {
                    self.rename_selected_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Title").explained(&hints::profiles::PROFILE_TITLE);
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.title_edit)
                        .hint_text("shown instead of the profile id"),
                )
                .explained(&hints::profiles::PROFILE_TITLE);
                if ui.button("Save title").explained(&hints::profiles::SAVE_TITLE).clicked()
                {
                    self.save_profile_display();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Description").explained(&hints::profiles::PROFILE_DESCRIPTION);
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.description_edit)
                        .hint_text("what this profile is for"),
                )
                .explained(&hints::profiles::PROFILE_DESCRIPTION);
            });
            ui.horizontal(|ui| {
                if ui.button("Export bundle…").explained(&hints::profiles::EXPORT_BUNDLE).clicked()
                {
                    self.export_profile_bundle_from_ui();
                }
                if ui.button("Import bundle…").explained(&hints::profiles::IMPORT_BUNDLE).clicked()
                {
                    self.import_profile_bundle_from_ui();
                }
            });
        });
    }
}
