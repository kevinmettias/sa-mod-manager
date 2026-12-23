use crate::prelude::*;
use eframe::egui;

use super::san_andreas_mod_ui::SanAndreasModUi;
use super::state::UiTab;

mod save_editor;


mod layout_metrics;
mod palette;
mod toolbar;
mod status_bar;
mod error_banner;
mod modals;
mod file_drops;
mod filters_panel;
mod overview_tab;
mod summary_tile;
mod compact_text;
mod profile_lifecycle;
mod profile_compare;
mod profile_launch_args;
mod mod_list;
mod library_tab;
mod content_tab;
mod mod_details;
mod import_tab;
mod modloader_tab;
mod run_tab;
mod telemetry_tab;
mod health_tab;
mod saves_tab;
mod completion_tab;
mod map_view;
mod game_tab;

use self::layout_metrics::{
    UI_TINY_GAP, UI_SMALL_GAP, PROFILE_COMBO_WIDTH, ANALYSIS_NOTES_MAX_HEIGHT, DETAIL_ROW_GAP,
    COMPACT_FIELD_WIDTH, MEDIUM_FIELD_WIDTH, WIDE_FIELD_WIDTH, LAUNCH_ARGS_FIELD_WIDTH,
    CARD_VERTICAL_GAP, CONTENT_GRID_COLUMNS,
};
use self::palette::{
    RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE, MODLOADER_BADGE_RED,
    MODLOADER_BADGE_GREEN, MODLOADER_BADGE_BLUE, ASI_BADGE_RED, ASI_BADGE_GREEN, ASI_BADGE_BLUE,
    MOD_COLORS, meta_color,
};
use self::overview_tab::readiness_label;
use self::summary_tile::{SummaryTile, summary_tile};
use self::compact_text::{stat_inline, clip_text};
use self::modloader_tab::{MODLOADER_DEFAULT_PRIORITY, MODLOADER_GRID_COLUMNS};

impl SanAndreasModUi
{

    /// The right detail pane: a top tab strip over the secondary views. The mod
    /// list stays put in the centre; only this pane changes with the tab.
    pub(super) fn detail_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.tab == UiTab::Health && self.doctor.is_none()
        {
            self.refresh_doctor();
        }
        if self.tab == UiTab::Health && self.update.status.is_none()
        {
            self.refresh_update_status();
        }
        if self.tab == UiTab::Health && !self.save_panel.sessions_checked
        {
            self.refresh_save_sessions();
        }
        if self.tab == UiTab::Saves && self.save_panel.policy.is_none()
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
        ui.add_space(UI_TINY_GAP);
        let context = crate::game::GameContext::resolve(&self.game_root());
        // The loader tab appears only when the loaded package declares a
        // loader runtime; its label comes from that package's infrastructure data.
        let loader_runtime = context.has_modloader_runtime();
        let loader_label = context
            .infrastructure_spec()
            .and_then(|spec| {
                spec.runtime_for_kind(RuntimeKind::Modloader)
                    .map(|runtime| runtime.name.clone())
            })
            .or_else(|| ContentCategory::for_viewer(ContentViewerKind::LoaderFolders).map(|cat| cat.label()))
            .unwrap_or_else(|| "Loader".to_string());
        if self.tab == UiTab::Loader && !loader_runtime
        {
            self.tab = UiTab::Game;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, UiTab::Content, "Content");
            if loader_runtime
            {
                ui.selectable_value(&mut self.tab, UiTab::Loader, loader_label);
            }
            ui.selectable_value(&mut self.tab, UiTab::Import, "Import");
            ui.selectable_value(&mut self.tab, UiTab::Run, "Play");
            ui.selectable_value(&mut self.tab, UiTab::Mods, "Library");
            ui.selectable_value(&mut self.tab, UiTab::Telemetry, "Telemetry");
            ui.selectable_value(&mut self.tab, UiTab::Health, "Health");
            ui.selectable_value(&mut self.tab, UiTab::Saves, "Saves");
            ui.selectable_value(&mut self.tab, UiTab::Completion, "Completion");
            ui.selectable_value(&mut self.tab, UiTab::Map, "Map");
            ui.selectable_value(&mut self.tab, UiTab::Game, "Game");
            ui.selectable_value(&mut self.tab, UiTab::Home, "Overview");
        });
        ui.separator();
        // Content and Library manage their own scrolling; wrap the rest so they
        // never overflow the pane.
        match self.tab
        {
            UiTab::Content => self.content_panel(ui),
            UiTab::Mods => self.mods_panel(ui),
            other => {
                egui::ScrollArea::vertical()
                    .id_salt("detail_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match other {
                        UiTab::Loader => self.modloader_panel(ui),
                        UiTab::Import => self.import_panel(ui),
                        UiTab::Run => self.run_panel(ui),
                        UiTab::Telemetry => self.telemetry_panel(ui),
                        UiTab::Health => self.health_panel(ui),
                        UiTab::Saves => self.saves_panel(ui),
                        UiTab::Completion => self.completion_panel(ui),
                        UiTab::Map => self.map_panel(ui),
                        UiTab::Game => self.game_panel(ui),
                        // Overview, plus the retired Profiles tab, land here.
                        _ => self.home_panel(ui),
                    });
            }
        }
    }
}

