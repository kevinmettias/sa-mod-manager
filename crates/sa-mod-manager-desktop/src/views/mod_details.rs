//! The sheet of one mod: what it is, which files it brings and shares, where
//! they go, and what the user wrote about it.

use eframe::egui::{self, Margin, vec2};
use super::super::state::ModConfigItem;
use super::super::window::{ManagerWindow, ModDetailsTab};
use super::cards::CARD_GAP;
use super::chips::choice;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::scroll_fade::show_faded;
use super::sheet::{Mark, SHEET_MARGIN, Sheet, sheet_strip};
use crate::theme::{CARD_CORNER, colors};
use super::{
    ANALYSIS_NOTES_MAX_HEIGHT, BTreeSet, ContentEntry, EffectiveDisplay, MOD_COLORS, ManualStepTarget, ProviderDifference,
    ReadmeOrderEntry, compose_command_line, human_bytes, local_datetime, is_documentation_target, key_value_of_line, log_warn,
    option_tree_lines, pair_lines_by_key, protected_target_kind_for_context,
};

mod overview_tab;
mod file_kinds;
mod files_tab;
mod versions_tab;
mod conflicts_tab;
mod roots_tab;
mod screenshots;
mod compose_targets;
mod steps_tab;
mod readme_tab;
mod notes_tab;

/// As tall as this where the window is, so that the Overview of most mods fits.
const SHEET_SIZE: egui::Vec2 = vec2(820.0, 800.0);

/// The mod a sheet is about, as every part of the sheet needs it.
pub(super) struct ShownMod
{
    item: ModConfigItem,
    display: EffectiveDisplay,
    picture: Option<egui::TextureId>,
    /// Where it can be read about.
    page: Option<String>,
}

impl ShownMod
{
    fn id(&self) -> &str
    {
        return &self.item.config.id;
    }
}

impl ManagerWindow
{
    /// The sheet of the mod that was asked for, while it is open.
    pub(crate) fn mod_details_window(&mut self, context: &egui::Context)
    {
        let Some((id, mut tab)) = self.mod_info.as_ref().map(|details| return (details.id.clone(), details.tab)) else
        {
            return;
        };
        let Some(shown) = self.shown_mod(context, &id) else
        {
            // It was taken out of the library.
            self.mod_info = None;
            return;
        };
        let told = self.standing_of(&shown);
        let sheet = Sheet {
            id: egui::Id::new("mod_details_window"),
            mark: Mark::Mod { id: &id, picture: shown.picture },
            title: &shown.display.title,
            told: &told,
            size: SHEET_SIZE,
            is_left_by_click: true,
        };
        let page_button = |ui: &mut egui::Ui| {
            let Some(page) = &shown.page else
            {
                return;
            };
            if labeled_button(ui, Icon::Link, "Its page", Weight::Plain).explained(hints::mods::ITS_PAGE.now(page)).clicked()
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(page));
            }
        };
        let shown_first = tab;
        let is_open = sheet.show(context, page_button, |ui| {
            self.details_tabs(ui, &shown, &mut tab);
            self.details_page(ui, &shown, tab);
        });
        // A page can lead to another one by itself.
        if tab != shown_first && let Some(details) = self.mod_info.as_mut()
        {
            details.tab = tab;
        }
        if !is_open
        {
            self.keep_typed_note(&id);
            self.mod_info = None;
        }
    }

    fn shown_mod(&mut self, context: &egui::Context, id: &str) -> Option<ShownMod>
    {
        let item = self.state.mods.iter().find(|item| return item.config.id == id)?.clone();
        let display = self.mod_display(id);
        let picture = display.thumbnail_path.as_deref().and_then(|path| return self.thumbnails.get_or_load(context, path));
        let picture = picture.map(|texture| return texture.id());
        let source_page = item.config.update_source.as_ref().and_then(|source| return source.page_url.clone());
        let is_page = |url: &String| return url.starts_with("https://") || url.starts_with("http://");
        let page = source_page.filter(is_page).or_else(|| return display.page_url.clone().filter(is_page));
        return Some(ShownMod { item, display, picture, page });
    }

    /// Whether the profile has it, who made it, and which version it is.
    fn standing_of(&self, shown: &ShownMod) -> String
    {
        let profile = self.profile_label(&self.selected_profile);
        let is_on = self.state.selected_profile.as_ref().and_then(|profile| {
            return profile.mods.iter().find(|entry| return entry.id == shown.item.config.id).map(|entry| return entry.enabled);
        });
        let standing = match is_on
        {
            Some(true) => format!("On in {profile}"),
            Some(false) => format!("Off in {profile}"),
            None => format!("Not in {profile}"),
        };
        let author = shown.display.author.as_ref().map(|author| return format!("by {author}"));
        let version = shown.display.version.as_ref().map(|version| return format!("version {version}"));
        return [Some(standing), author, version].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
    }

    /// What can be looked at. What the mod has nothing of is left out.
    fn details_tabs(&self, ui: &mut egui::Ui, shown: &ShownMod, tab: &mut ModDetailsTab)
    {
        let Some(details) = &self.mod_info else
        {
            return;
        };
        let config = &shown.item.config;
        let shared = self.content.index.as_ref().map(|index| return conflicts_tab::shared_files(&index.entries, shown.id()).count());
        let versions = details.versions.as_ref().map(Vec::len);
        let texts = details.readmes.len();
        let by_hand = config.manual_payloads.len();
        let is_told = texts > 0 || !config.readme_conflicts.is_empty();
        let tabs = [
            (ModDetailsTab::Overview, &hints::mods::TAB_OVERVIEW, None, true),
            (ModDetailsTab::Files, &hints::mods::TAB_FILES, Some(details.files.len()), true),
            (ModDetailsTab::Conflicts, &hints::mods::TAB_CONFLICTS, shared, true),
            (ModDetailsTab::Roots, &hints::mods::TAB_ROOTS, Some(config.install_roots.len()), true),
            (ModDetailsTab::Steps, &hints::mods::TAB_STEPS, Some(by_hand), by_hand > 0),
            (ModDetailsTab::Readme, &hints::mods::TAB_README, Some(texts), is_told),
            (ModDetailsTab::Versions, &hints::mods::TAB_VERSIONS, versions, true),
            (ModDetailsTab::Notes, &hints::mods::TAB_NOTES, None, true),
        ];
        sheet_strip(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (own, hint, count, is_offered) in tabs
                {
                    if is_offered || *tab == own
                    {
                        choice(ui, tab, own, hint.name, count).explained(hint);
                    }
                }
            });
        });
    }

    fn details_page(&mut self, ui: &mut egui::Ui, shown: &ShownMod, tab: ModDetailsTab)
    {
        match tab
        {
            ModDetailsTab::Overview => scrolled(ui, "overview", |ui| self.mod_details_overview_tab(ui, shown)),
            ModDetailsTab::Files => self.mod_details_files_tab(ui),
            ModDetailsTab::Conflicts => scrolled(ui, "conflicts", |ui| self.mod_details_conflicts_tab(ui, shown.id())),
            ModDetailsTab::Roots => scrolled(ui, "roots", |ui| self.mod_details_roots_tab(ui, &shown.item)),
            ModDetailsTab::Versions => scrolled(ui, "versions", |ui| self.mod_details_versions_tab(ui, shown.id())),
            ModDetailsTab::Steps => scrolled(ui, "steps", |ui| self.mod_details_steps_tab(ui, &shown.item)),
            ModDetailsTab::Readme => scrolled(ui, "readme", |ui| self.mod_details_readme_tab(ui, &shown.item)),
            ModDetailsTab::Notes => scrolled(ui, "notes", |ui| self.mod_details_notes_tab(ui, &shown.item)),
        }
    }
}

/// A page of the sheet: cards below each other, that scroll together.
fn scrolled(ui: &mut egui::Ui, name: &str, draw: impl FnOnce(&mut egui::Ui))
{
    ui.visuals_mut().panel_fill = colors(ui).window;
    // The round corners of the sheet stay free of the page that fades out above them.
    let height = ui.available_height() - f32::from(CARD_CORNER);
    let list = egui::ScrollArea::vertical().id_salt(("mod_details", name)).auto_shrink(false).max_height(height);
    show_faded(ui, list, |ui| {
        egui::Frame::new().inner_margin(Margin::same(SHEET_MARGIN as i8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = CARD_GAP;
            ui.set_min_width(ui.available_width());
            draw(ui);
        });
    });
}
