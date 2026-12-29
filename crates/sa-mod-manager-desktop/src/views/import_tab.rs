//! The Import page: packages are dropped on it, any number at once. Each is read
//! straight away, and what it would bring into the game is told before anything is
//! written.

use eframe::egui::{self, vec2};
use std::collections::BTreeMap;
use std::path::PathBuf;
use super::cards::CARD_GAP;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{counted, page_head};
use super::scroll_fade::show_faded;
use crate::window::{ImportTray, ManagerWindow, ReadmeProposal, TrayStep};
use crate::widgets::selected_profile_entries;

mod drop_place;
mod brought_packages;
mod downloads_card;
mod picked_package;
mod readme_advice;
mod latest_imports;
mod modded_by_hand;
#[cfg(test)]
mod tests;

use self::brought_packages::brought_packages;
use self::downloads_card::downloads_card;
use self::drop_place::drop_place;
use self::picked_package::picked_package;

const PERCENT_SCALE: f32 = 100.0;

/// From this width on the picked package stands beside the lists.
const WITH_TWO_SIDES: f32 = 1040.0;

/// The part of the lists, and the most they take.
const LIST_SHARE: f32 = 0.42;
const WIDEST_LISTS: f32 = 620.0;

/// What somebody asked for on the page.
enum ImportAsk
{
    ChooseFiles,
    ChooseFolder,
    /// List another folder than that of the downloads, or the usual one again.
    OtherDownloads,
    UsualDownloads,
    Bring(PathBuf),
    Pick(PathBuf),
    PutAway(PathBuf),
    /// Take what is done or cannot be imported off the page.
    PutDoneAway,
    Import { path: PathBuf, switch_on: bool },
    /// Do not import it after all, while it waits for its turn.
    NotYet(PathBuf),
    EveryImport,
    SwitchOn(String),
    Approve(String),
    Details(String),
    Advice { id: String, proposal: Box<ReadmeProposal> },
}

/// What the packages stand beside: the mods of the profile, and what else runs.
struct Around
{
    profile: String,
    /// The mods of the profile and whether they are on, by their ids in small letters.
    mods: BTreeMap<String, bool>,
    /// The names of the mods that are on, by their ids.
    names: BTreeMap<String, String>,
    pictures: BTreeMap<String, egui::TextureId>,
    /// What an import has to wait for.
    waits_for: Option<String>,
}

impl Around
{
    fn is_on(&self, id: &str) -> Option<bool>
    {
        return self.mods.get(&id.to_lowercase()).copied();
    }

    fn name<'a>(&'a self, id: &'a str) -> &'a str
    {
        return self.names.get(id).map_or(id, String::as_str);
    }
}

impl ManagerWindow
{
    pub(crate) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        self.watch_downloads(ui.ctx());
        self.compare_packages();
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        let mut asks = Vec::new();
        let settled = self.import.settled();
        page_head(ui, &hints::import::IMPORT, "Look at what a mod brings, then let it in. Nothing of the game changes until you play", |ui| {
            if settled > 1
            {
                let text = format!("Import all {settled}");
                if labeled_button(ui, Icon::Import, &text, Weight::Main).explained(hints::import::IMPORT_ALL.named(&text)).clicked()
                {
                    asks.push(ImportAsk::EveryImport);
                }
            }
        });
        let around = self.around_imports(ui.ctx());
        // The page draws the packages while it changes the window around them.
        let mut tray = std::mem::take(&mut self.import);
        let whole = ui.available_size();
        if whole.x >= WITH_TWO_SIDES
        {
            let lists = (whole.x * LIST_SHARE).min(WIDEST_LISTS);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = CARD_GAP;
                let below = egui::Layout::top_down(egui::Align::Min);
                ui.allocate_ui_with_layout(vec2(lists, whole.y), below, |ui| {
                    show_faded(ui, egui::ScrollArea::vertical().id_salt("import_lists").auto_shrink(false), |ui| {
                        self.import_lists(ui, &mut tray, &around, &mut asks);
                    });
                });
                ui.allocate_ui_with_layout(vec2(whole.x - lists - CARD_GAP, whole.y), below, |ui| {
                    ui.spacing_mut().item_spacing.y = CARD_GAP;
                    if tray.picked_package().is_some()
                    {
                        picked_package(ui, &mut tray, &around, true, &mut asks);
                    }
                    else
                    {
                        self.latest_imports(ui);
                    }
                });
            });
        }
        else
        {
            show_faded(ui, egui::ScrollArea::vertical().id_salt("import_page").auto_shrink(false), |ui| {
                ui.spacing_mut().item_spacing.y = CARD_GAP;
                drop_place(ui, tray.packages.is_empty(), &mut asks);
                brought_packages(ui, &tray, &around, &mut asks);
                picked_package(ui, &mut tray, &around, false, &mut asks);
                downloads_card(ui, &mut tray, &mut asks);
                self.modded_by_hand_card(ui);
            });
        }
        self.import = tray;
        for ask in asks
        {
            self.follow_import_ask(ask);
        }
    }

    fn import_lists(&mut self, ui: &mut egui::Ui, tray: &mut ImportTray, around: &Around, asks: &mut Vec<ImportAsk>)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        drop_place(ui, tray.packages.is_empty(), asks);
        brought_packages(ui, tray, around, asks);
        downloads_card(ui, tray, asks);
        self.modded_by_hand_card(ui);
    }

    /// Hold what was read of the packages against the mods that are on.
    fn compare_packages(&mut self)
    {
        let mods = selected_profile_entries(&self.state, &self.selected_profile);
        let order: Vec<String> = mods.into_iter().map(|entry| return entry.id).collect();
        for package in &mut self.import.packages
        {
            // What is in the library already is part of what it would be compared with.
            if let Some(known) = package.known.as_mut().filter(|_| return !matches!(package.step, TrayStep::Done(_)))
            {
                known.compare(&order, self.content.index.as_ref(), &self.content.names);
            }
        }
    }

    fn around_imports(&mut self, context: &egui::Context) -> Around
    {
        let mut pictures = BTreeMap::new();
        for (id, path) in &self.content.pictures
        {
            if let Some(picture) = self.thumbnails.get_or_load(context, path)
            {
                pictures.insert(id.clone(), picture.id());
            }
        }
        let mods = selected_profile_entries(&self.state, &self.selected_profile);
        let waits_for = self.task.as_ref().filter(|_| return !self.import.is_importing()).map(|task| return task.label.clone());
        return Around {
            profile: self.selected_profile.clone(),
            mods: mods.into_iter().map(|entry| return (entry.id.to_lowercase(), entry.enabled)).collect(),
            names: self.content.names.clone(),
            pictures,
            waits_for,
        };
    }

    fn follow_import_ask(&mut self, ask: ImportAsk)
    {
        match ask
        {
            ImportAsk::ChooseFiles => self.browse_package_files(),
            ImportAsk::ChooseFolder => self.browse_package_folder(),
            ImportAsk::OtherDownloads => self.browse_downloads_folder(),
            ImportAsk::UsualDownloads =>
            {
                self.import.downloads.folder = None;
                self.import.downloads.renew();
            }
            ImportAsk::Bring(path) => self.bring_packages(vec![path]),
            ImportAsk::Pick(path) => self.import.picked = Some(path),
            ImportAsk::PutAway(path) => self.import.put_away(&path),
            ImportAsk::PutDoneAway => self.import.put_done_away(),
            ImportAsk::Import { path, switch_on } => self.ask_for_import(&path, switch_on),
            ImportAsk::NotYet(path) =>
            {
                if let Some(package) = self.import.package_mut(&path).filter(|package| return matches!(package.step, TrayStep::Asked { .. }))
                {
                    package.step = TrayStep::Ready;
                }
            }
            ImportAsk::EveryImport => self.ask_for_every_import(true),
            ImportAsk::SwitchOn(id) => self.switch_mod_on(&id),
            ImportAsk::Approve(id) => self.approve_mod(&id),
            ImportAsk::Details(id) => self.open_mod_details(&id),
            ImportAsk::Advice { id, proposal } => self.accept_readme_proposal(&id, &proposal),
        }
    }
}

/// `48 files  ·  12.3 MB`
fn size_in_words(files: usize, bytes: u64) -> String
{
    return format!("{}  \u{b7}  {}", counted(files, "file", "files"), crate::prelude::human_bytes(bytes));
}
