//! The Content tab: what the profile materializes, by category, with a viewer per category.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::{choice, toggle};
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{Figure, figure_tiles, page_head, titled_card, told};
use super::search_field::search_field;
use super::super::window::ManagerWindow;
use crate::theme::colors;
use super::{ContentEntry, CONTENT_GRID_COLUMNS, FolderLoaderPriorities, FolderLoaderLogSummary, ScriptDiagnostics, ContentCategory, UI_SMALL_GAP, loader_conflicts, group_entries, CARD_VERTICAL_GAP, ContentIndex};

use crate::planning::ContentCategories;

mod file_table;
mod viewer_table;
mod viewer_routing;
mod declared_viewer;
mod loader_folders;
mod script_health;

/// The search of the page beside its toggle.
const SEARCH_WIDTH: f32 = 260.0;

use self::file_table::{CONTENT_GRID_MIN_COL_WIDTH, ROW_CAP, content_table};
use self::viewer_table::viewer_table;
use self::viewer_routing::{ContentViewContext, content_group_view};
use self::declared_viewer::{ViewerStyle, declared_viewer};
use self::loader_folders::loader_folder_panels;
use self::script_health::script_health_panel;

impl ManagerWindow
{
    /// The content categories of the managed game: those of the last content
    /// scan, or what the loaded packages declare before the first one.
    pub(crate) fn content_categories(&self) -> ContentCategories
    {
        return match &self.content.index
        {
            Some(index) => index.categories.clone(),
            None => ContentCategories::of_game(&self.game_root()),
        };
    }

    /// What the selected profile really brings into the game, by kind, with the
    /// mod that wins each file and the ones it covers.
    pub(crate) fn content_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let is_scanned = self.content.index.is_some();
        let mut is_scan_asked = false;
        page_head(ui, "Content", "Every file this profile brings, and the mod that wins it", |ui| {
            let weight = if is_scanned { Weight::Plain } else { Weight::Main };
            is_scan_asked = labeled_button(ui, Icon::Reload, if is_scanned { "Scan again" } else { "Scan" }, weight)
                .on_hover_text("Read every enabled mod's files and rebuild the conflict index")
                .clicked();
        });
        if is_scan_asked
        {
            self.rescan_content();
        }

        // Take the cached index out so the filter controls can mutate `self`
        // freely while the (borrowed) index is rendered; it is restored after.
        let Some(index) = self.content.index.take() else
        {
            titled_card(ui, Icon::Content, "Not scanned yet", |ui| {
                told(ui, "A scan reads the files of every enabled mod. It then shows what each mod brings, and which mod wins where two bring the same file.");
                told(ui, "A mod further down in the list covers the ones above it, unless a winner was chosen for a file on the Play page.");
            });
            return;
        };
        self.content_body(ui, &index);
        self.content.index = Some(index);
    }

    pub(super) fn content_body(&mut self, ui: &mut egui::Ui, index: &ContentIndex)
    {
        let warning = colors(ui).warning;
        figure_tiles(ui, &[
            Figure::new("Files", index.entries.len()),
            Figure::new("Brought by several mods", index.conflict_count()).colored_if(index.conflict_count() > 0, warning),
            Figure::new("Mods not read", index.not_indexed.len()).colored_if(!index.not_indexed.is_empty(), warning),
        ]);
        if !index.not_indexed.is_empty()
        {
            told(ui, &format!("Not read, because they are not in the library: {}", index.not_indexed.join(", ")));
        }
        ui.horizontal_wrapped(|ui| {
            choice(ui, &mut self.content.category, None, "All", Some(index.entries.len()));
            for category in index.categories.all()
            {
                let count = index.category_count(&category);
                if count > 0
                {
                    let label = category.label().to_string();
                    choice(ui, &mut self.content.category, Some(category), &label, Some(count));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            search_field(ui, &mut self.content.search, SEARCH_WIDTH, ["Search the files", "File or mod"]);
            toggle(ui, &mut self.content.conflicts_only, Icon::Warning, "Only shared files").on_hover_text("Show only files written by more than one enabled mod");
        });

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
            told(ui, "No file matches.");
            return;
        }
        let count = if rows.len() == 1 { "1 file".to_string() } else { format!("{} files", rows.len()) };
        match selected_category.as_ref()
        {
            Some(category) => told(ui, &format!("{count}. {}", category.description())),
            None => told(ui, &count),
        }

        let conflict_color = warning;
        // Cloned out so the tailored viewers can borrow them inside the closure.
        let priorities = self.folder_priorities.to_owned();
        let loader_log = self.loader_log.to_owned();
        let script_diagnostics = self.script_diagnostics.to_owned();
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
                        loader_log: loader_log.as_ref(),
                        script_diagnostics: script_diagnostics.as_ref(),
                        categories: &index.categories,
                    },
                ),
                // "All" stays a single flat table across every category.
                None => content_table(ui, "content_grid_all", &rows, conflict_color),
            });
    }
}
