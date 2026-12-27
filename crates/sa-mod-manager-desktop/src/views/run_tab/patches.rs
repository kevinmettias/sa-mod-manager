//! The profile patch editor.

use eframe::egui;
use super::super::icons::Icon;
use super::rules_in_words;
use super::super::page_parts::{fold_card, kept_line, picker, told, text_field};
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{list_profile_patches, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH};

pub(in crate::views) const PATCH_OPERATIONS: [&str; 6] = [
    "set-key",
    "remove-key",
    "replace-line",
    "remove-line",
    "insert-after",
    "append-line",
];

impl ManagerWindow
{

    /// Render the profile patch editor.
    pub(in crate::views) fn run_panel_patches(&mut self, ui: &mut egui::Ui)
    {
        let patches = list_profile_patches(&self.game_root(), &self.selected_profile)
            .unwrap_or_default();
        let count = rules_in_words(patches.len(), "Lines and settings changed in config files");
        fold_card(Icon::Edit, "Profile patches", &count).show(ui, |ui| {
            told(ui, "Applied after the mods are copied, so no mod is changed by them.");
            let mut remove: Option<String> = None;
            for (target, operations) in &patches
            {
                let count = operations.as_array().map(Vec::len).unwrap_or(0);
                let changes = if count == 1 { "1 change".to_string() } else { format!("{count} changes") };
                if kept_line(ui, &format!("{target}  ·  {changes}"), None)
                {
                    remove = Some(target.clone());
                }
            }
            if let Some(target) = remove
            {
                self.remove_profile_patches_for_target(&target);
            }
            ui.horizontal(|ui| {
                picker("patch-operation")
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
                    text_field(&mut self.inputs.patch.target)
                        .hint_text("data/settings.ini"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.match_text)
                        .hint_text("match text"),
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.line)
                        .hint_text("replacement line"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.key).hint_text("key"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.value).hint_text("value"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.section)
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
