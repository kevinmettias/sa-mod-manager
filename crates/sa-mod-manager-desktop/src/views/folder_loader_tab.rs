//! The page of a game's mod loader: its folders in the order of their numbers, to be
//! dragged into another one, and beside them what these numbers decide and what the
//! loader wrote when the game last ran.

use eframe::egui::{self, vec2};
use std::collections::BTreeMap;
use super::cards::CARD_GAP;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{counted, nothing_here, page_head};
use super::scroll_fade::show_faded;
use crate::prelude::FolderLoaderLogSummary;
use crate::state::UiTab;
use crate::window::{FileOrder, LadderRow, LoaderLadder, ManagerWindow};

mod ladder_list;
mod beside_ladder;

use self::beside_ladder::beside_ladder;
use self::ladder_list::ladder_list;

/// From this width on what the numbers decide stands beside the ladder.
const WITH_TWO_SIDES: f32 = 1040.0;

const LADDER_SHARE: f32 = 0.56;
const WIDEST_LADDER: f32 = 940.0;

/// How many kinds of files are named where there is little room.
const MOST_KINDS: usize = 3;

/// How many files are in the folder, and of what kinds.
fn told_files(row: &LadderRow, most: usize) -> String
{
    let files = counted(row.files, "file", "files");
    let kinds: Vec<String> = row.kinds.iter().take(most).map(|(kind, _)| return kind.short_label()).collect();
    return if kinds.is_empty() { files } else { format!("{files}: {}", kinds.join(", ")) };
}

/// What somebody asked for on the page.
#[derive(Clone, Debug, PartialEq)]
enum LoaderAsk
{
    /// Give these folders these numbers, whatever the order of the mods says.
    Numbers(Vec<(String, i32)>),
    /// Let the folder have the number that the order of the mods gives.
    FollowOrder(String),
    /// Look at this folder, or at all of them.
    Pick(Option<String>),
    Details(String),
    /// Show the files of the mod with this name.
    Files(String),
    WriteNow,
}

/// What the page draws from.
struct LoaderLook<'a>
{
    ladder: &'a LoaderLadder,
    /// The name of the loader.
    loader: &'a str,
    /// The highest number there is.
    limit: i32,
    picked: Option<&'a str>,
    pictures: BTreeMap<String, egui::TextureId>,
    log: Option<&'a FolderLoaderLogSummary>,
}

impl LoaderLook<'_>
{
    /// The mod of a folder, as people know it.
    fn name<'text>(&'text self, folder: &'text str) -> &'text str
    {
        return self.ladder.row(folder).map_or(folder, |row| return &row.name);
    }

    fn paint_tile(&self, ui: &egui::Ui, area: egui::Rect, folder: &str, shown: f32)
    {
        if let Some(row) = self.ladder.row(folder)
        {
            super::mod_tile::paint_mod_tile(ui, area, [&row.mod_id, &row.name], self.pictures.get(&row.mod_id).copied(), shown);
        }
    }
}

impl ManagerWindow
{
    /// The numbers are those a run writes: by the order of the mods, and what the
    /// user gave instead, which is kept for each profile.
    pub(crate) fn folder_loader_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let loader = self.content_categories().loader_folders().label().to_string();
        self.refresh_loader_ladder();
        let ladder = self.content.ladder.take();
        let about = ladder.as_ref().map_or_else(|| return "The order in which it takes the files of the mods".to_string(), |ladder| {
            return format!("{} loaded. Where two have the same file, the one further up wins", counted(ladder.loaded(), "folder is", "folders are"));
        });
        let mut asks = Vec::new();
        page_head(ui, &loader, &about, |ui| {
            let hint = format!("A run from the manager uses these numbers by itself. This writes them into the settings of {loader}, for a game that you start without the manager");
            if ladder.is_some() && labeled_button(ui, Icon::Check, "Write to the game", Weight::Plain).on_hover_text(hint).clicked()
            {
                asks.push(LoaderAsk::WriteNow);
            }
        });
        let Some(ladder) = ladder else
        {
            self.not_read_card(ui);
            return;
        };
        if ladder.rows.is_empty()
        {
            nothing_here(ui, &format!("Nothing for {loader} yet"), "Once a mod that it loads is on, its folder stands here with its number.");
        }
        else
        {
            self.loader_sides(ui, &ladder, &loader, &mut asks);
        }
        let numbers: BTreeMap<String, i32> = ladder.rows.iter().map(|row| return (row.folder.clone(), row.priority)).collect();
        self.content.ladder = Some(ladder);
        for ask in asks
        {
            self.follow_loader_ask(ask, &numbers);
        }
    }

    /// Work out the ladder again where a number was changed since.
    pub(super) fn refresh_loader_ladder(&mut self)
    {
        let Some(index) = &self.content.index else
        {
            return;
        };
        if self.content.ladder.as_ref().is_some_and(|ladder| return ladder.is_for(&self.priority_overrides))
        {
            return;
        }
        let by_order = self.folder_priorities.clone().unwrap_or_else(|| {
            let mut all_the_same = crate::prelude::FolderLoaderPriorities::default();
            all_the_same.default = crate::planning::LoaderRules::of_game(&self.game_root()).scale().default;
            return all_the_same;
        });
        self.content.ladder = Some(LoaderLadder::of(index, &self.content.names, &by_order, &self.priority_overrides));
    }

    fn loader_sides(&mut self, ui: &mut egui::Ui, ladder: &LoaderLadder, loader: &str, asks: &mut Vec<LoaderAsk>)
    {
        let mut pictures = BTreeMap::new();
        for (id, path) in &self.content.pictures
        {
            if let Some(picture) = self.thumbnails.get_or_load(ui.ctx(), path)
            {
                pictures.insert(id.clone(), picture.id());
            }
        }
        let look = LoaderLook {
            ladder,
            loader,
            limit: crate::planning::LoaderRules::of_game(&self.game_root()).scale().limit,
            picked: self.content.ladder_pick.as_deref().filter(|folder| return ladder.row(folder).is_some()),
            pictures,
            log: self.loader_log.as_ref(),
        };
        let whole = ui.available_size();
        if whole.x < WITH_TWO_SIDES
        {
            show_faded(ui, egui::ScrollArea::vertical().id_salt("loader_page").auto_shrink(false), |ui| {
                ui.spacing_mut().item_spacing.y = CARD_GAP;
                ladder_list(ui, &look, asks);
                beside_ladder(ui, &look, asks);
            });
            return;
        }
        let first = (whole.x * LADDER_SHARE).min(WIDEST_LADDER);
        let below = egui::Layout::top_down(egui::Align::Min);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = CARD_GAP;
            ui.allocate_ui_with_layout(vec2(first, whole.y), below, |ui| {
                show_faded(ui, egui::ScrollArea::vertical().id_salt("loader_ladder").auto_shrink(false), |ui| ladder_list(ui, &look, asks));
            });
            ui.allocate_ui_with_layout(vec2(whole.x - first - CARD_GAP, whole.y), below, |ui| {
                show_faded(ui, egui::ScrollArea::vertical().id_salt("loader_beside").auto_shrink(false), |ui| {
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    beside_ladder(ui, &look, asks);
                });
            });
        });
    }

    fn follow_loader_ask(&mut self, ask: LoaderAsk, numbers: &BTreeMap<String, i32>)
    {
        match ask
        {
            LoaderAsk::Numbers(changed) => self.set_folder_loader_priorities(&changed),
            LoaderAsk::FollowOrder(folder) => self.set_folder_loader_priority(&folder, None),
            LoaderAsk::Pick(folder) => self.content.ladder_pick = folder,
            LoaderAsk::Details(id) => self.open_mod_details(&id),
            LoaderAsk::Files(name) =>
            {
                self.content.category = None;
                self.content.conflicts_only = false;
                self.content.order = FileOrder::Mods;
                self.content.search = name;
                self.tab = UiTab::Content;
            }
            LoaderAsk::WriteNow => self.apply_folder_loader_priorities(numbers),
        }
    }
}

#[cfg(test)]
mod tests;
