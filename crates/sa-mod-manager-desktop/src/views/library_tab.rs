//! The Library: every mod that was imported, by name, whether the profile has
//! it or not. Each opens to show where its files go.

use eframe::egui::{self, vec2};
use super::super::state::UiTab;
use super::super::window::{LibrarySide, ManagerWindow};
use super::chips::choice;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{nothing_here, page_head};
use super::scroll_fade::show_faded;
use super::search_field::search_field;
use super::{ModInstallRootJson, PROFILE_COMBO_WIDTH};

mod imported_mod;
mod install_locations;

const SEARCH_MARGIN: f32 = 58.0;

/// The most the list takes of a wide window.
const WIDEST_LIST: f32 = 1100.0;

impl ManagerWindow
{
    pub(crate) fn mods_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.set_max_width(ui.available_width().min(WIDEST_LIST));
        let all = self.state.mods.len();
        let inside = self.state.mods.iter().filter(|item| return item.in_selected_profile).count();
        let about = match all
        {
            0 => "Every mod that you import is kept here".to_string(),
            1 => "One imported mod".to_string(),
            _ => format!("{all} imported mods, {inside} of them in {}", self.profile_label(&self.selected_profile)),
        };
        page_head(ui, &hints::mods::LIBRARY, &about, |ui| {
            if labeled_button(ui, Icon::Import, "Import", Weight::Plain).explained(hints::mods::IMPORT_A_MOD.named("Import")).clicked()
            {
                self.tab = UiTab::Import;
            }
        });
        if all == 0
        {
            nothing_here(ui, "Nothing is imported yet", "Drop a package on the window, or choose one with Import.");
            return;
        }
        // The field draws its margin outside of the width it is given.
        let width = ui.available_width() - SEARCH_MARGIN;
        search_field(ui, &mut self.library.search, width, &hints::mods::SEARCH_LIBRARY);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let side = &mut self.library.side;
            choice(ui, side, LibrarySide::All, "All", Some(all)).explained(&hints::mods::WHOLE_LIBRARY);
            choice(ui, side, LibrarySide::InProfile, "In the profile", Some(inside)).explained(&hints::mods::IN_THE_PROFILE);
            choice(ui, side, LibrarySide::Outside, "Not in it", Some(all.saturating_sub(inside))).explained(&hints::mods::NOT_IN_IT);
        });
        ui.add_space(6.0);
        self.library_list(ui);
    }

    fn library_list(&mut self, ui: &mut egui::Ui)
    {
        let search = self.library.search.trim().to_lowercase();
        let entries = self.library_entries();
        let side = self.library.side;
        let inside: std::collections::BTreeSet<String> =
            self.state.mods.iter().filter(|item| return item.in_selected_profile).map(|item| return item.config.id.clone()).collect();
        let is_shown = |id: &str| return match side
        {
            LibrarySide::All => true,
            LibrarySide::InProfile => inside.contains(id),
            LibrarySide::Outside => !inside.contains(id),
        };
        let shown: Vec<_> = entries.iter().filter(|entry| return is_shown(&entry.id) && entry.matches(&search)).collect();
        if shown.is_empty()
        {
            nothing_here(ui, "No mod fits", "Change the words, or look at all of the library.");
            return;
        }
        show_faded(ui, egui::ScrollArea::vertical().id_salt("library_list").auto_shrink([false, false]), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for entry in shown
            {
                self.imported_mod(ui, entry);
            }
        });
    }
}
