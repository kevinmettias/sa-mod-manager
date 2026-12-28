//! The Content tab: what the profile materializes, by category, with a viewer per category.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::{choice, toggle};
use super::compact_text::as_sentence;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{Figure, figure_tiles, nothing_here, page_head, titled_card, told};
use super::search_field::search_field;
use super::super::window::ManagerWindow;
use crate::theme::{self, colors};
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
const NARROWEST_SEARCH: f32 = 120.0;

/// What stands beside the search, with the margins of the field.
const BESIDE_SEARCH: f32 = 215.0;

use self::file_table::{ROW_CAP, content_table};
use self::viewer_table::{TableLook, viewer_table};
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
        page_head(ui, "Content", "Every file this profile brings, and the mod that wins it", |ui| self.read_again_button(ui));

        // Take the cached index out so the filter controls can mutate `self`
        // freely while the (borrowed) index is rendered; it is restored after.
        let Some(index) = self.content.index.take() else
        {
            self.not_read_card(ui);
            return;
        };
        self.content_body(ui, &index);
        self.content.index = Some(index);
    }

    /// Reads the files of the mods again; while they are read it says so.
    pub(super) fn read_again_button(&mut self, ui: &mut egui::Ui)
    {
        if self.content.scan.is_running()
        {
            ui.label(theme::muted(ui, "Reading the files…"));
            ui.spinner();
            return;
        }
        let button = labeled_button(ui, Icon::Reload, "Read again", Weight::Plain);
        if button.on_hover_text("Read the files of the mods again, after you changed some of them yourself").clicked()
        {
            self.rescan_content();
        }
    }

    /// What stands in place of what the files of the mods would tell.
    pub(super) fn not_read_card(&self, ui: &mut egui::Ui)
    {
        match &self.content.failure
        {
            Some(reason) => titled_card(ui, Icon::Warning, "The files could not be compared", |ui| told(ui, &as_sentence(reason))),
            None => titled_card(ui, Icon::Content, "Reading the files", |ui| {
                told(ui, "The files of every mod that is on are read, to see what each mod brings and which one wins where two bring the same file.");
            }),
        }
    }

    pub(super) fn content_body(&mut self, ui: &mut egui::Ui, index: &ContentIndex)
    {
        if index.entries.is_empty() && index.not_indexed.is_empty()
        {
            nothing_here(ui, "No mod brings a file yet", "Once a mod is on, its files stand here, each with the mod that wins it.");
            return;
        }
        let warning = colors(ui).warning;
        figure_tiles(ui, &[
            Figure::new("Files", index.entries.len()),
            Figure::new("In several mods", index.conflict_count()).colored_if(index.conflict_count() > 0, warning),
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
                    let (name, hint) = (category.short_label(), category.label());
                    let shown = choice(ui, &mut self.content.category, Some(category), &name, Some(count));
                    if hint != name
                    {
                        shown.on_hover_text(hint);
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            let width = (ui.available_width() - BESIDE_SEARCH).clamp(NARROWEST_SEARCH, SEARCH_WIDTH);
            search_field(ui, &mut self.content.search, width, ["Search the files", "File or mod"]);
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
                    || entry.providers.iter().any(|id| {
                        let name = self.content.names.get(id);
                        return id.to_ascii_lowercase().contains(&needle) || name.is_some_and(|name| return name.to_lowercase().contains(&needle));
                    })
            })
            .collect();

        if rows.is_empty()
        {
            told(ui, "No file matches.");
            return;
        }
        // The choice above has the number of all of them already.
        let of_kind = selected_category.as_ref().map_or(index.entries.len(), |category| return index.category_count(category));
        if rows.len() < of_kind
        {
            told(ui, &format!("{} of {of_kind} files", rows.len()));
        }
        if let Some(category) = selected_category.as_ref()
        {
            told(ui, &category.description());
        }

        let conflict_color = warning;
        // Cloned out so the tailored viewers can borrow them inside the closure.
        let priorities = self.folder_priorities.as_ref().map(|table| return table.with_changes(&self.priority_overrides));
        let loader_log = self.loader_log.to_owned();
        let script_diagnostics = self.script_diagnostics.to_owned();
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        super::scroll_fade::show_faded(ui, area, |ui| match selected_category
            {
                // A specific category is shown the way its package describes.
                Some(category) => content_group_view(
                    ui,
                    &category,
                    &rows,
                    ContentViewContext {
                        conflict_color,
                        names: &self.content.names,
                        priorities: priorities.as_ref(),
                        loader_log: loader_log.as_ref(),
                        script_diagnostics: script_diagnostics.as_ref(),
                        categories: &index.categories,
                    },
                ),
                // "All" stays a single flat table across every category.
                None => content_table(ui, &rows, TableLook { conflict_color, names: &self.content.names }),
            });
    }
}
