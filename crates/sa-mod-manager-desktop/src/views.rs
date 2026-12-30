use crate::prelude::*;
use eframe::egui;

use super::window::ManagerWindow;
use super::state::UiTab;

mod save_editor;


mod layout_metrics;
mod palette;
mod toolbar;
mod navigation;
mod game_facts;
mod minimized_game;
mod phone_card;
mod icons;
mod kinds;
mod record_table;
mod typed_value;
mod cards;
mod chips;
mod motion;
mod progress_marks;
mod gain_line;
mod status_bar;
mod error_banner;
mod failure_card;
mod modals;
mod file_drops;
mod finder;
mod overview_tab;
mod mod_tile;
mod drag_reorder;
mod mod_texts;
mod tree_list;
pub(crate) mod mod_words;
mod scroll_fade;
mod search_field;
mod found_words;
mod switch;
mod compact_text;
mod crash_words;
mod profile_compare;
mod profile_settings;
mod mod_list;
mod library_tab;
mod content_tab;
mod mod_details;
mod import_tab;
mod folder_loader_tab;
mod run_tab;
mod scan_findings;
mod telemetry_tab;
mod health_tab;
mod saves_tab;
mod completion_tab;
mod apply_review;
mod save_marks_bar;
mod save_questions;
#[cfg(test)]
mod shown_words;
mod save_picker;
mod package_notice;
mod state_marks;
mod fact_table;
pub(crate) mod hint;
pub(crate) mod hints;
mod first_of_kind;
mod page_columns;
mod page_outline;
mod page_parts;
mod paths;
mod sheet;
pub(crate) mod moments;
mod map_view;
mod game_tab;
mod bytes_tab;
mod memory_tab;
mod games_shelf;
mod steam_tab;

use self::layout_metrics::{
    PROFILE_COMBO_WIDTH, ANALYSIS_NOTES_MAX_HEIGHT, DETAIL_ROW_GAP,
    COMPACT_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, WIDE_FIELD_WIDTH, LAUNCH_ARGS_FIELD_WIDTH,
    CARD_VERTICAL_GAP,
};
pub(crate) use self::completion_tab::{KeptLists, open_route_menu};
pub(crate) use self::save_editor::take_find_key;
pub(crate) use self::mod_list::open_drawer;
pub(crate) use self::page_parts::open_cards;
pub(crate) use self::map_view::phone_places::phone_places;
pub(crate) use self::toolbar::paint_program_mark;
pub(crate) use self::icons::{Icon, Weight, labeled_button};
use self::palette::{MOD_COLORS, meta_color};
use self::compact_text::clip_text;

/// The most a page with columns takes of a very wide window.
const WIDEST_PAGE: f32 = 2400.0;

impl ManagerWindow
{

    /// The page that is open: beside the mods when it is about them, and in
    /// the whole window otherwise.
    pub(super) fn detail_panel(&mut self, ui: &mut egui::Ui)
    {
        // Never quite away: a page that comes from nothing would flicker.
        ui.set_opacity(0.3 + 0.7 * self::motion::appearing(ui.ctx(), egui::Id::new("page"), self.tab.as_key()));
        if matches!(self.tab, UiTab::Home | UiTab::Run | UiTab::Health)
        {
            self.watch_health(ui.ctx());
        }
        else
        {
            self.know_health(ui.ctx());
        }
        if matches!(self.tab, UiTab::Home | UiTab::Run | UiTab::Telemetry)
        {
            self.watch_crashes(ui.ctx());
        }
        self.watch_game(ui.ctx());
        self.watch_steam(ui.ctx());
        if self.tab == UiTab::Health && self.update.status.is_none()
        {
            self.refresh_update_status();
        }
        if self.tab == UiTab::Health && !self.save_panel.sessions_checked
        {
            self.refresh_save_sessions();
        }
        if matches!(self.tab, UiTab::Home | UiTab::Saves | UiTab::Completion | UiTab::Map | UiTab::Bytes) && self.save_panel.policy.is_none()
        {
            self.refresh_saves();
        }
        if self.tab == UiTab::Run
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && self
                .environment
                .as_ref()
                .map(|(profile, _)| profile != &self.selected_profile)
                .unwrap_or(true)
        {
            self.refresh_environment();
        }
        let facts = self::game_facts::GameFacts::of(ui.ctx(), &self.inputs.game_root);
        // The loader's page is there only when the game's package declares a
        // runtime with folder priorities; its name is that runtime's.
        if self.tab == UiTab::Loader && facts.loader.is_none()
        {
            self.tab = UiTab::Game;
        }
        // Content, Library, Import, the loader's page and the save views manage their own scrolling; wrap the rest so they
        // never overflow the pane.
        match self.tab
        {
            UiTab::Completion => self.completion_panel(ui),
            UiTab::Map => self.map_panel(ui),
            UiTab::Content => self.content_panel(ui),
            UiTab::Mods => self.mods_panel(ui),
            UiTab::Import => self.import_panel(ui),
            UiTab::Loader => self.folder_loader_panel(ui),
            UiTab::Bytes => self.bytes_panel(ui),
            other => {
                let area = egui::ScrollArea::vertical().id_salt("detail_scroll").auto_shrink([false, false]);
                self::scroll_fade::show_faded(ui, area, |ui| {
                    // Long lines are hard to read, however wide the window is.
                    let has_columns = matches!(other, UiTab::Memory | UiTab::Home | UiTab::Profiles | UiTab::Run | UiTab::Telemetry | UiTab::Health | UiTab::Saves | UiTab::Steam | UiTab::Game);
                    let widest = if has_columns { WIDEST_PAGE } else { self::page_columns::WIDEST_COLUMN };
                    ui.set_max_width(ui.available_width().min(widest));
                    match other {
                    UiTab::Run => self.run_panel(ui),
                    UiTab::Telemetry => self.telemetry_panel(ui),
                    UiTab::Health => self.health_panel(ui),
                    UiTab::Saves => self.saves_panel(ui),
                    UiTab::Steam => self.steam_panel(ui),
                    UiTab::Game => self.game_panel(ui),
                    UiTab::Memory => self.memory_panel(ui),
                    // Overview, plus the retired Profiles tab, land here.
                    _ => self.home_panel(ui),
                    }
                });
            }
        }
    }
}

