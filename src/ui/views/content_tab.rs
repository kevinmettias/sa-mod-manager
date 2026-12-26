//! The Content tab: what the profile materializes, by category, with a viewer per category.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT, SanAndreasModUi,
};
use super::{ContentEntry, CONTENT_GRID_COLUMNS, ModLoaderPriorities, ModLoaderLogSummary, CleoDiagnostics, ContentCategory, UI_SMALL_GAP, modloader_conflicts, group_entries, MODLOADER_DEFAULT_PRIORITY, CARD_VERTICAL_GAP, DETAIL_ROW_GAP, ContentIndex, summary_tile, SummaryTile, WIDE_FIELD_WIDTH};

use crate::planning::ContentCategories;

mod file_table;
mod viewer_table;
mod viewer_routing;
mod declared_viewer;
mod loader_folders;
mod script_health;

use self::file_table::{CONTENT_GRID_MIN_COL_WIDTH, ROW_CAP, content_table};
use self::viewer_table::viewer_table;
use self::viewer_routing::{ContentViewContext, content_group_view};
use self::declared_viewer::{ViewerStyle, declared_viewer};
use self::loader_folders::loader_folder_panels;
use self::script_health::script_health_panel;

impl SanAndreasModUi
{
    /// The content categories of the managed game: those of the last content
    /// scan, or what the loaded packages declare before the first one.
    pub(in crate::ui) fn content_categories(&self) -> ContentCategories
    {
        return match &self.content.index
        {
            Some(index) => index.categories.clone(),
            None => ContentCategories::of_game(&self.game_root()),
        };
    }

    /// The SA-native "Data tab": what the selected profile actually materializes,
    /// grouped by category (ModLoader / CLEO / ASI / direct resources) with the
    /// load-order winner for every file and the mods it overwrites.
    pub(in crate::ui) fn content_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Content");
        ui.label(
            "Everything the selected profile materializes, by content category, with the \
             load-order winner for each file. Later mods (lower in the load order) overwrite earlier ones. \
             A per-file winner override can change what a run copies; the mod's Conflicts tab, \
             `conflicts` and `explain` show the effective winner.",
        );
        ui.separator();

        let mut rescan = false;
        ui.horizontal(|ui| {
            rescan = ui
                .button("Scan / refresh")
                .on_hover_text("Read every enabled mod's files and rebuild the conflict index")
                .clicked();
            ui.separator();
            ui.label(format!("Profile: {}", self.selected_profile));
        });
        if rescan
        {
            self.rescan_content();
        }

        // Take the cached index out so the filter controls can mutate `self`
        // freely while the (borrowed) index is rendered; it is restored after.
        let Some(index) = self.content.index.take() else {
            ui.add_space(DETAIL_ROW_GAP);
            ui.weak(
                "No content scanned yet. Click Scan / refresh to analyze the profile's enabled mods.",
            );
            return;
        };
        self.content_body(ui, &index);
        self.content.index = Some(index);
    }

    pub(super) fn content_body(&mut self, ui: &mut egui::Ui, index: &ContentIndex)
    {
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Files", value: &index.entries.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Conflicts", value: &index.conflict_count().to_string() });
            summary_tile(ui, SummaryTile { label: "Not indexed", value: &index.not_indexed.len().to_string() });
        });        if !index.not_indexed.is_empty()
        {
            ui.weak(format!(
                "Not indexed (import to the library to include): {}",
                index.not_indexed.join(", ")
            ));
        }
        ui.separator();

        // Category chips (only those with content) plus an "All" reset.
        ui.horizontal_wrapped(|ui| {
            let all_clicked = ui
                .selectable_label(
                    self.content.category.is_none(),
                    format!("All ({})", index.entries.len()),
                )
                .clicked();
            if all_clicked
            {
                self.content.category = None;
            }
            for category in index.categories.all()
            {
                let count = index.category_count(&category);
                if count == 0
                {
                    continue;
                }
                let selected = self.content.category.as_ref() == Some(&category);
                let category_clicked = ui
                    .selectable_label(selected, format!("{} ({count})", category.label()))
                    .clicked();
                if category_clicked
                {
                    self.content.category = Some(category);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.content.conflicts_only, "Conflicts only")
                .on_hover_text("Show only files written by more than one enabled mod");
            ui.separator();
            ui.label("Filter");
            ui.add_sized(
                [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.content.search)
                    .hint_text("target path or mod id"),
            );
        });
        ui.separator();

        let needle = self.content.search.trim().to_ascii_lowercase();
        let selected_category = self.content.category.clone();
        let conflicts_only = self.content.conflicts_only;
        let rows: Vec<&ContentEntry> = index
            .entries
            .iter()
            .filter(|entry| selected_category.as_ref().is_none_or(|cat| entry.category == *cat))
            .filter(|entry| !conflicts_only || entry.is_conflict())
            .filter(|entry| {
                needle.is_empty()
                    || entry.target.to_ascii_lowercase().contains(&needle)
                    || entry
                        .providers
                        .iter()
                        .any(|id| id.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        if rows.is_empty()
        {
            ui.label("No files match the current filter.");
            return;
        }
        ui.label(format!("{} files shown", rows.len()));
        if let Some(category) = selected_category.as_ref()
        {
            ui.weak(category.description());
        }
        ui.add_space(UI_SMALL_GAP);

        let conflict_color = ui.visuals().warn_fg_color;
        // Cloned out so the tailored viewers can borrow them inside the closure.
        let priorities = self.modloader_priorities.to_owned();
        let modloader_log = self.modloader_log.to_owned();
        let cleo_diagnostics = self.cleo_diagnostics.to_owned();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match selected_category
            {
                // A specific category is shown the way its package describes.
                Some(category) => content_group_view(
                    ui,
                    &category,
                    &rows,
                    ContentViewContext {
                        conflict_color,
                        priorities: priorities.as_ref(),
                        modloader_log: modloader_log.as_ref(),
                        cleo_diagnostics: cleo_diagnostics.as_ref(),
                        categories: &index.categories,
                    },
                ),
                // "All" stays a single flat table across every category.
                None => content_table(ui, "content_grid_all", &rows, conflict_color),
            });
    }
}
