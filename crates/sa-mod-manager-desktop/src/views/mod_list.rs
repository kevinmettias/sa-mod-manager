//! The profile's mods in the order they load: the head with the search and the
//! filters, the list, and the drawers below it.

use eframe::egui::{self, Margin};
use super::super::window::ManagerWindow;
use super::super::state::UiTab;
use super::super::theme;
use super::super::widgets::selected_profile_entries;
use super::icons::{Icon, Weight, labeled_button};
use super::{
    ANALYSIS_NOTES_MAX_HEIGHT, BTreeMap, BTreeSet, EffectiveDisplay, GameCompatEvaluation, GameCompatStatus, GameInstall,
    ModContentFlags, ModInstallRootJson, ModOverwriteState, PathBuf, ProfileModActivation, ProfileModEntry, ProfileRootOverride,
    RuntimeCapability, Separator, meta_color, per_mod_flags,
};

mod conflict_pairs;
mod drag_reorder;
mod drawers;
mod flags;
mod list_head;
mod order_list;
mod root_overrides;
mod row;
mod row_presentations;
mod separators;
mod setup_state;
mod visible_mods;

impl ManagerWindow
{
    /// The mods beside the page that is open about them.
    pub(crate) fn mods_center_panel(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        self.mod_list_drawers(ui, &entries);
        egui::CentralPanel::default().frame(egui::Frame::NONE.inner_margin(Margin { bottom: 8, ..Margin::ZERO })).show_inside(ui, |ui| {
            self.mod_list_head(ui, &entries);
            ui.add_space(6.0);
            if entries.is_empty()
            {
                self.no_mods_yet(ui);
                return;
            }
            let visible = self.compute_visible_mods(&entries);
            self.mod_order_list(ui, &entries, visible.as_ref());
        });
    }

    fn no_mods_yet(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(64.0);
        ui.vertical_centered(|ui| {
            ui.label(theme::strong(ui, "This profile has no mods yet", theme::SUBTITLE_SIZE));
            ui.label(theme::muted(ui, "Import a package, or take a mod you already have from the library."));
            ui.add_space(8.0);
            if labeled_button(ui, Icon::Import, "Import a mod", Weight::Main).clicked()
            {
                self.tab = UiTab::Import;
            }
            if labeled_button(ui, Icon::Library, "Open the library", Weight::Plain).clicked()
            {
                self.tab = UiTab::Mods;
            }
        });
    }
}
