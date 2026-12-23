//! The Library tab: one config card per imported mod with its install-root editor.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::super::state::{ModConfigItem, UiTab};
use super::super::widgets::should_add_mod_to_profile;
use super::{summary_tile, SummaryTile, CARD_VERTICAL_GAP, ModInstallRootJson, WIDE_FIELD_WIDTH, Path, PROFILE_COMBO_WIDTH};

impl SanAndreasModUi
{
    pub(in crate::ui) fn mods_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Library");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Imported mods", value: &self.state.mods.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Selected", value: &self.state.mods.iter().filter(|item| item.in_selected_profile).count().to_string() });
            summary_tile(ui, SummaryTile { label: "Install roots", value: &self.state.mods.iter().map(|item| item.config.install_roots.len()).sum::<usize>().to_string() });
        });        ui.label(
            "Review imported packages, edit install roots, and select mods for the active profile.",
        );
        ui.separator();
        if self.state.mods.is_empty()
        {
            ui.label("No imported mods.");
            if ui.button("Import a mod").clicked()
            {
                self.tab = UiTab::Import;
            }
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in self.state.mods.clone()
            {
                self.mod_config_card(ui, &item);
                ui.add_space(CARD_VERTICAL_GAP);
            }
        });
    }
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn mod_config_card(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        ui.group(|ui| {
            self.mod_config_card_header(ui, item);
            let path_display = item.path.display().to_string();
            ui.monospace(format!("config: {path_display}"));
            ui.monospace(format!("package: {}", item.config.package.display()));
            if let Some(source_root) = &item.config.source_root
            {
                ui.monospace(format!("library files: {}", source_root.display()));
            }
            ui.separator();
            ui.strong("Install locations");
            if item.config.install_roots.is_empty()
            {
                ui.label("No install roots were detected. Review this package before running it.");
            }
            for (idx, root) in item.config.install_roots.iter().enumerate()
            {
                self.mod_install_root_editor(ui, item, idx, root);
            }
        });
    }
}

impl SanAndreasModUi
{
    fn install_kind_options(&self) -> Vec<String>
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        let mut options = std::collections::BTreeSet::new();
        if let Some(spec) = context.placement_spec()
        {
            for destination in spec.destinations.keys()
            {
                options.insert(destination.as_str().to_string());
            }
            for alias in spec.destination_aliases.keys()
            {
                options.insert(alias.clone());
            }
        }
        if options.is_empty()
        {
            for rule in crate::settings::content_category_rules()
            {
                for kind in &rule.match_kinds
                {
                    options.insert(kind.clone());
                }
            }
        }
        return options.into_iter().collect();
    }

    pub(super) fn mod_install_root_editor(
        &mut self,
        ui: &mut egui::Ui,
        item: &ModConfigItem,
        root_index: usize,
        root: &ModInstallRootJson,
    )
    {
        let key = mod_root_edit_key(&item.path, root_index);
        let mut save_root = None;
        let kind_options = self.install_kind_options();
        let edit = self
            .mod_root_edits
            .entry(key.clone())
            .or_insert_with(|| root.clone());
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut edit.enabled, "enabled");
                ui.checkbox(&mut edit.optional, "optional");
                ui.label(format!("root {root_index}"));
            });
            ui.horizontal(|ui| {
                ui.label("source");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut edit.source),
                );
                ui.label("target");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut edit.target),
                );
            });
            ui.horizontal(|ui| {
                ui.label("kind");
                install_kind_combo(ui, &key, &mut edit.kind, &kind_options);
                if ui.button("Save root").clicked()
                {
                    save_root = Some(edit.clone());
                }
                if ui.button("Reset").clicked()
                {
                    *edit = root.clone();
                }
            });
        });
        if let Some(updated) = save_root
        {
            // Keep the in-progress edit on failure so a rejected source/target can
            // be corrected instead of silently reverting.
            if self.should_save_mod_install_root(&item.path, root_index, updated)
            {
                self.mod_root_edits.remove(&key);
            }
        }
    }
}

pub(super) fn mod_root_edit_key(path: &Path, root_index: usize) -> String
{
    return format!("{}#{root_index}", path.display());
}

/// The install-root kinds the active package declares in its placement policy:
/// destination keys plus legacy spelling aliases.
pub(super) fn install_kind_combo(
    ui: &mut egui::Ui,
    id_source: &str,
    kind: &mut String,
    options: &[String],
)
{
    egui::ComboBox::from_id_salt(format!("kind_{id_source}"))
        .selected_text(kind.clone())
        .width(PROFILE_COMBO_WIDTH)
        .show_ui(ui, |ui| {
            for option in options
            {
                ui.selectable_value(kind, option.clone(), option);
            }
        });
}

impl SanAndreasModUi
{
    pub(in crate::ui) fn mod_config_card_header(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let display = self.mod_display(&item.config.id);
        ui.horizontal(|ui| {
            ui.heading(&display.title)
                .on_hover_text(format!("id: {}", item.config.id));
            ui.separator();
            ui.label(format!(
                "{} install locations",
                item.config.install_roots.len()
            ));
            ui.label(if item.in_selected_profile {
                "selected"
            } else {
                "not selected"
            });
            if should_add_mod_to_profile(ui, item)
            {
                self.add_mod_to_profile(&item.config.id);
            }
            if ui
                .button("Export .wrap…")
                .on_hover_text(
                    "Write this mod's library files and install roots into a .wrap package that \
                     re-analyzes with the same layout",
                )
                .clicked()
            {
                self.export_mod_wrap(&item.config.id);
            }
            if ui
                .button("Remove from manager")
                .on_hover_text("Remove this mod's config and library; its folders move to trash")
                .clicked()
            {
                self.request_remove_library_mod(&item.config.id);
            }
        });
    }
}
