//! The profile patch editor.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{list_profile_patches, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH};

pub(in crate::ui::views) const PATCH_OPERATIONS: [&str; 6] = [
    "set-key",
    "remove-key",
    "replace-line",
    "remove-line",
    "insert-after",
    "append-line",
];

impl SanAndreasModUi
{

    /// Render the profile patch editor.
    pub(in crate::ui::views) fn run_panel_patches(&mut self, ui: &mut egui::Ui)
    {
        let patches = list_profile_patches(&self.game_root(), &self.selected_profile)
            .unwrap_or_default();
        ui.collapsing("Profile patches (applied after copies)", |ui| {
            let mut remove: Option<String> = None;
            for (target, operations) in &patches
            {
                let count = operations.as_array().map(Vec::len).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.monospace(format!("{target} ({count} op(s))"));
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(target.clone());
                    }
                });
            }
            if let Some(target) = remove
            {
                self.remove_profile_patches_for_target(&target);
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("patch-operation")
                    .selected_text(&self.inputs.patch.operation)
                    .show_ui(ui, |ui| {
                        for operation in PATCH_OPERATIONS
                        {
                            ui.selectable_value(
                                &mut self.inputs.patch.operation,
                                operation.to_string(),
                                operation,
                            );
                        }
                    });
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.target)
                        .hint_text("data/settings.ini"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.match_text)
                        .hint_text("match text"),
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.line)
                        .hint_text("replacement line"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.key).hint_text("key"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.value).hint_text("value"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.section)
                        .hint_text("[section]"),
                );
            });
            if ui
                .button("Add patch")
                .on_hover_text(
                    "set/remove-key understand key=value, key: value and token tables; \
                     section scopes INI keys",
                )
                .clicked()
            {
                self.add_profile_patch_from_inputs();
            }
        });

    }
}
