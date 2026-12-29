//! The Content tab: what the profile materializes, by category, with a viewer per category.

use eframe::egui;
use std::collections::BTreeMap;
use super::cards::CARD_GAP;
use super::chips::{Chip, choice};
use super::compact_text::as_sentence;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::page_parts::{counted, nothing_here, notice, page_head, thousands, titled_card, told, told_line};
use super::search_field::search_field;
use super::tree_list::{TreeAsk, TreeLook, tree_list};
use super::super::window::{FileOrder, FileWish, ListedFiles, LoaderLadder, ManagerWindow};
use crate::model::RuntimeCapability;
use crate::state::UiTab;
use crate::theme::{self, colors};
use crate::widgets::selected_profile_entries;
use super::{ContentEntry, FolderLoaderPriorities, ScriptDiagnostics, ContentCategory, group_entries, CARD_VERTICAL_GAP, ContentIndex};

use crate::planning::ContentCategories;

mod viewer_table;
mod viewer_routing;
mod declared_viewer;
mod script_health;

/// What the page is for, before anything is known of the files.
const UNREAD: &str = "Every file this profile brings, and the mod that wins it";

const CONTROL_GAP: f32 = 6.0;

const SEARCH_WIDTH: f32 = 340.0;
const NARROWEST_SEARCH: f32 = 130.0;
const SEARCH_MARGINS: f32 = 34.0;

/// What stands beside the search, with the margins of the field: the choice of
/// the order with the two buttons that fold, and the choice of shared files.
const BESIDE_SEARCH: f32 = 284.0;
const SHARED_CHOICE: f32 = 104.0;

use self::viewer_table::{TableLook, viewer_table};
use self::viewer_routing::{ContentViewContext, content_group_view, runtime_panels};
use self::declared_viewer::{ViewerStyle, declared_viewer};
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
        let in_folders = self.content.ladder.as_ref().map_or(0, LoaderLadder::shared_files);
        let about = self.content.index.as_ref().map_or_else(|| return UNREAD.to_string(), |index| return told_of(index, in_folders));
        page_head(ui, hints::content::CONTENT.named("Files"), &about, |ui| self.read_again_button(ui));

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
            ui.label(theme::muted(ui, "Reading the files…")).explained(&hints::content::READING);
            ui.spinner().explained(&hints::content::READING);
            return;
        }
        let button = labeled_button(ui, Icon::Reload, "Read again", Weight::Plain);
        if button.explained(&hints::content::READ_AGAIN).clicked()
        {
            self.rescan_content();
        }
    }

    /// What stands in place of what the files of the mods would tell.
    pub(super) fn not_read_card(&self, ui: &mut egui::Ui)
    {
        match &self.content.failure
        {
            Some(reason) => titled_card(ui, Icon::Warning, &hints::content::NOT_COMPARED, |ui| told(ui, &as_sentence(reason))),
            None => titled_card(ui, Icon::Content, &hints::content::READING, |ui| {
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
        if !index.not_indexed.is_empty()
        {
            let told = format!("Not read, because they are not in the library: {}", index.not_indexed.join(", "));
            notice(ui, Icon::Warning, colors(ui).warning, &told).explained(&hints::content::NOT_READ);
        }
        self.kind_choice(ui, index);
        // Files that the package describes no parts of stand in the tree.
        let viewer = self.content.category.as_ref().map(ContentCategory::viewer);
        let has_tree = viewer.as_ref().is_none_or(|viewer| return viewer.sections.is_empty());
        let has_priorities = viewer.is_some_and(|viewer| return viewer.priority_source.is_some());
        let priorities = self.folder_priorities.as_ref().map(|table| return table.with_changes(&self.priority_overrides));
        let is_folded = self.file_controls(ui, index, has_tree);
        let wish = FileWish {
            category: self.content.category.clone(),
            search: self.content.search.clone(),
            only_shared: self.content.conflicts_only,
            order: if has_tree { self.content.order } else { FileOrder::Folders },
            priorities: priorities.clone().filter(|_| return has_priorities),
        };
        let known = self.content.listed.take().filter(|listed| return listed.wish == wish);
        let mut listed = known.unwrap_or_else(|| return self.listed_files(wish, index));
        if let Some(is_open) = is_folded
        {
            listed.fold_all(&mut self.content.folds, is_open);
        }
        if listed.places.is_empty()
        {
            told_line(ui, "No file matches.").explained(&hints::content::FILES_SHOWN);
        }
        else
        {
            // The choice above has the number of all of them already.
            let of_kind = self.content.category.as_ref().map_or(index.entries.len(), |category| return index.category_count(category));
            if listed.places.len() < of_kind
            {
                let shown = format!("{} of {}", thousands(listed.places.len()), counted(of_kind, "file", "files"));
                told_line(ui, &shown).explained(&hints::content::FILES_SHOWN);
            }
            if let Some(category) = &self.content.category
            {
                told_line(ui, &category.description()).explained(hints::content::ABOUT_KIND.named(category.label()));
            }
            self.way_to_the_loader(ui);
            if has_tree
            {
                self.file_tree(ui, index, &mut listed, priorities.as_ref());
            }
            else
            {
                self.described_files(ui, index, &listed, priorities.as_ref());
            }
        }
        self.content.listed = Some(listed);
    }

    fn listed_files(&self, wish: FileWish, index: &ContentIndex) -> ListedFiles
    {
        // The mods stand in the order that the list of the profile has them in.
        let mods = selected_profile_entries(&self.state, &self.selected_profile);
        let order: Vec<String> = mods.into_iter().map(|entry| return entry.id).collect();
        return ListedFiles::of(wish, &index.entries, &self.content.names, &order, Some(index.categories.loader_folders()));
    }

    /// A chip for each kind of file there is.
    fn kind_choice(&mut self, ui: &mut egui::Ui, index: &ContentIndex)
    {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(CONTROL_GAP);
            choice(ui, &mut self.content.category, None, "All", Some(index.entries.len())).explained(&hints::content::ALL_KINDS);
            for category in index.categories.all()
            {
                let count = index.category_count(&category);
                if count > 0
                {
                    let (name, about) = (category.short_label(), hints::content::KIND.named(category.label()).about(category.description()));
                    choice(ui, &mut self.content.category, Some(category), &name, Some(count)).explained(about);
                }
            }
        });
    }

    /// The search over the files, and how they are listed. Tells whether all
    /// folders are to open or to close.
    fn file_controls(&mut self, ui: &mut egui::Ui, index: &ContentIndex, has_tree: bool) -> Option<bool>
    {
        let shared = index.conflict_count();
        let mut is_folded = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(CONTROL_GAP);
            let beside = if has_tree { BESIDE_SEARCH } else { 0.0 } + if shared > 0 { SHARED_CHOICE } else { 0.0 };
            let room = ui.available_width() - beside;
            // Where the rest leaves it too little, it takes a line of its own.
            let width = if room < NARROWEST_SEARCH { ui.available_width() - SEARCH_MARGINS } else { room.min(SEARCH_WIDTH) };
            search_field(ui, &mut self.content.search, width, &hints::content::SEARCH_FILES);
            if has_tree
            {
                let order = &mut self.content.order;
                choice(ui, order, FileOrder::Folders, "By folder", None).explained(&hints::content::BY_FOLDER);
                choice(ui, order, FileOrder::Mods, "By mod", None).explained(&hints::content::BY_MOD);
            }
            if shared > 0 || self.content.conflicts_only
            {
                let chip = Chip::new("Shared", self.content.conflicts_only).icon(Icon::Warning).count(thousands(shared));
                let now = if self.content.conflicts_only { "Only these files are listed" } else { "" };
                if chip.show(ui).explained(hints::content::SHARED.now(now)).clicked()
                {
                    self.content.conflicts_only = !self.content.conflicts_only;
                }
            }
            if !has_tree
            {
                return;
            }
            for (icon, hint, is_open) in [(Icon::OpenAll, &hints::content::OPEN_ALL, true), (Icon::CloseAll, &hints::content::CLOSE_ALL, false)]
            {
                if icon_button(ui, icon, hint).clicked()
                {
                    is_folded = Some(is_open);
                }
            }
        });
        return is_folded;
    }

    fn file_tree(&mut self, ui: &mut egui::Ui, index: &ContentIndex, listed: &mut ListedFiles, priorities: Option<&FolderLoaderPriorities>)
    {
        let mut pictures = BTreeMap::new();
        for (id, path) in &self.content.pictures
        {
            if let Some(picture) = self.thumbnails.get_or_load(ui.ctx(), path)
            {
                pictures.insert(id.clone(), picture.id());
            }
        }
        let rules = self.winner_rules();
        let look = TreeLook { entries: &index.entries, names: &self.content.names, pictures: &pictures, rules: &rules, newcomer: None };
        let rows = listed.rows(&self.content.folds);
        let above = |ui: &mut egui::Ui| {
            if let Some(category) = &self.content.category
            {
                runtime_panels(ui, category, self.viewer_context(ui, index, priorities));
            }
        };
        match tree_list(ui, listed, &rows, &look, above)
        {
            Some(TreeAsk::Fold { key, is_open }) => listed.fold(&mut self.content.folds, key, is_open),
            Some(TreeAsk::Details(id)) => self.open_mod_details(&id),
            Some(TreeAsk::Winner { target, id }) => self.set_file_winner(&target, &id),
            Some(TreeAsk::ByOrder { pattern }) => self.remove_file_winner(&pattern),
            None =>
            {}
        }
    }

    /// For the files of the loader: how many of them its numbers decide, and the
    /// way to the page that has the numbers.
    fn way_to_the_loader(&mut self, ui: &mut egui::Ui)
    {
        let is_of_loader = |category: &ContentCategory| return category.capabilities().contains(&RuntimeCapability::FolderPriorities);
        let Some(category) = self.content.category.as_ref().filter(|category| return is_of_loader(category)) else
        {
            return;
        };
        let loader = category.label();
        let shared = self.content.ladder.as_ref().map_or(0, LoaderLadder::shared_files);
        let words = match shared
        {
            0 => "No two of these folders have the same file.".to_string(),
            1 => "1 file is in several of these folders. The one with the highest number wins.".to_string(),
            count => format!("{} files are in several of these folders. The one with the highest number wins.", thousands(count)),
        };
        ui.horizontal_wrapped(|ui| {
            told_line(ui, &words).explained(&hints::content::IN_LOADER_FOLDERS);
            let way = hints::content::CHANGE_NUMBERS.now(format!("They are on the page of {loader}"));
            if labeled_button(ui, Icon::Sliders, "Change the numbers", Weight::Plain).explained(way).clicked()
            {
                self.tab = UiTab::Loader;
            }
        });
    }

    /// The files of one kind, in the parts that its package describes.
    fn described_files(&self, ui: &mut egui::Ui, index: &ContentIndex, listed: &ListedFiles, priorities: Option<&FolderLoaderPriorities>)
    {
        let Some(category) = &self.content.category else
        {
            return;
        };
        let context = self.viewer_context(ui, index, priorities);
        let area = egui::ScrollArea::vertical().auto_shrink([false, false]);
        super::scroll_fade::show_faded(ui, area, |ui| content_group_view(ui, category, &files_of(index, listed), context));
    }

    fn viewer_context<'a>(&'a self, ui: &egui::Ui, index: &'a ContentIndex, priorities: Option<&'a FolderLoaderPriorities>) -> ContentViewContext<'a>
    {
        return ContentViewContext {
            conflict_color: colors(ui).warning,
            names: &self.content.names,
            priorities,
            script_diagnostics: self.script_diagnostics.as_ref(),
            categories: &index.categories,
        };
    }
}

fn files_of<'a>(index: &'a ContentIndex, listed: &ListedFiles) -> Vec<&'a ContentEntry>
{
    return listed.places.iter().filter_map(|place| return index.entries.get(*place)).collect();
}

/// What the profile brings, in two sentences. `in_folders` is how many files are
/// in several folders of the loader, which each have their own place.
fn told_of(index: &ContentIndex, in_folders: usize) -> String
{
    if index.entries.is_empty()
    {
        return UNREAD.to_string();
    }
    let mods: std::collections::BTreeSet<&String> = index.entries.iter().flat_map(|entry| return &entry.providers).collect();
    let shared = match index.conflict_count().saturating_add(in_folders)
    {
        0 => "No two mods bring the same one".to_string(),
        1 => "1 is in more than one mod".to_string(),
        shared => format!("{} are in more than one mod", thousands(shared)),
    };
    return format!("{} from {}. {shared}.", counted(index.entries.len(), "file", "files"), counted(mods.len(), "mod", "mods"));
}
