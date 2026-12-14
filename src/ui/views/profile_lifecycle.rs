//! Profile lifecycle actions: set active, copy, rename and delete.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{ProfileModActivation, COMPACT_FIELD_WIDTH};

/// Two compact fields side by side.
pub(super) const DOUBLE_WIDTH: f32 = 2.0;

impl SanAndreasModUi
{
    /// Profile lifecycle actions that were previously CLI-only: set-active,
    /// copy, rename, and delete.
    pub(super) fn profile_management_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Set active")
                    .on_hover_text("Use this profile by default (like `profile-use`)")
                    .clicked()
                {
                    self.set_active_selected_profile();
                }
                if ui
                    .button("All off (vanilla)")
                    .on_hover_text("Disable every mod so the next run is vanilla")
                    .clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Disabled);
                }
                if ui
                    .button("All on")
                    .on_hover_text("Enable every mod in this profile")
                    .clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Enabled);
                }
                if ui
                    .button("Delete")
                    .on_hover_text("Delete this profile (asks first)")
                    .clicked()
                {
                    self.request_delete_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Copy to");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.copy),
                );
                if ui.button("Copy").clicked()
                {
                    self.copy_selected_profile();
                }
                ui.label("Rename to");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.rename),
                );
                if ui.button("Rename").clicked()
                {
                    self.rename_selected_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Title");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.title_edit)
                        .hint_text("shown instead of the profile id"),
                );
                if ui
                    .button("Save title")
                    .on_hover_text(
                        "Show this title in the profile picker and headings; the profile id and \
                         every environment/save-set key stay unchanged",
                    )
                    .clicked()
                {
                    self.save_profile_display();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Description");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.description_edit)
                        .hint_text("what this profile is for"),
                );
            });
            ui.horizontal(|ui| {
                if ui
                    .button("Export bundle…")
                    .on_hover_text(
                        "Save this profile and its mod configs as a portable JSON bundle \
                         (mod sources stay behind; re-import those packages where you load it)",
                    )
                    .clicked()
                {
                    self.export_profile_bundle_from_ui();
                }
                if ui
                    .button("Import bundle…")
                    .on_hover_text(
                        "Load a profile bundle exported elsewhere; an existing profile of the \
                         same name is not overwritten",
                    )
                    .clicked()
                {
                    self.import_profile_bundle_from_ui();
                }
            });
        });
    }
}
