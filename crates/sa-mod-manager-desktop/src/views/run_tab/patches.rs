//! The profile patch editor.

use eframe::egui;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::Icon;
use super::rules_in_words;
use super::super::page_parts::{fold_card, kept_line, picker, told, text_field};
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{list_profile_patches, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH};

/// The kinds of change, each by the name that a profile keeps it under.
pub(in crate::views) const PATCH_OPERATIONS: [&Hint; 6] = [
    &hints::launch::PATCH_SET_KEY,
    &hints::launch::PATCH_REMOVE_KEY,
    &hints::launch::PATCH_REPLACE_LINE,
    &hints::launch::PATCH_REMOVE_LINE,
    &hints::launch::PATCH_INSERT_AFTER,
    &hints::launch::PATCH_APPEND_LINE,
];

impl ManagerWindow
{

    /// Render the profile patch editor.
    pub(in crate::views) fn run_panel_patches(&mut self, ui: &mut egui::Ui)
    {
        let patches = list_profile_patches(&self.game_root(), &self.selected_profile)
            .unwrap_or_default();
        let count = rules_in_words(patches.len(), "Lines and settings changed in config files");
        fold_card(Icon::Edit, &hints::launch::PATCHES, &count).show(ui, |ui| {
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
                let shown = picker("patch-operation")
                    .selected_text(&self.inputs.patch.operation)
                    .show_ui(ui, |ui| {
                        for operation in PATCH_OPERATIONS
                        {
                            ui.selectable_value(
                                &mut self.inputs.patch.operation,
                                operation.name.to_string(),
                                operation.name,
                            )
                            .explained(operation);
                        }
                    });
                shown.response.explained(hints::launch::PATCH_KIND.now(&self.inputs.patch.operation));
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.target)
                        .hint_text("data/settings.ini"),
                )
                .explained(&hints::launch::PATCH_FILE);
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.match_text)
                        .hint_text("match text"),
                )
                .explained(&hints::launch::PATCH_MATCH);
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.line)
                        .hint_text("replacement line"),
                )
                .explained(&hints::launch::PATCH_LINE);
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.key).hint_text("key"),
                )
                .explained(&hints::launch::PATCH_KEY);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.value).hint_text("value"),
                )
                .explained(&hints::launch::PATCH_VALUE);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.patch.section)
                        .hint_text("[section]"),
                )
                .explained(&hints::launch::PATCH_SECTION);
            });
            if ui
                .button("Add patch")
                .explained(&hints::launch::PATCH_ADD)
                .clicked()
            {
                self.add_profile_patch_from_inputs();
            }
        });

    }
}
