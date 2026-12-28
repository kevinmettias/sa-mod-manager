//! The head over the order list: the profile and what can be done with all of
//! its mods, the search, and the filters.

use eframe::egui::{self, Key, Modifiers, Vec2, vec2};
use super::super::page_parts::{page_head, picker};
use super::super::super::window::{ManagerWindow, ModStatusFilter};
use super::super::chips::{choice, counted_row, toggle};
use super::super::hint::Said;
use super::super::icons::{ICON_BUTTON_SIDE, ICON_SIDE, Icon, Weight, labeled_button};
use super::super::search_field::search_field;
use super::ProfileModEntry;
use crate::model::ContentCategory;
use crate::theme::{self, colors};

/// The search takes what the filters leave it, between these widths.
const NARROWEST_SEARCH: f32 = 120.0;
const WIDEST_SEARCH: f32 = 320.0;

/// The box of the kinds gives up some of its width before it goes to a line of its own.
const KIND_WIDTH: f32 = 140.0;
const NARROWEST_KIND: f32 = 104.0;
/// Its list is wider, for a name with the number of mods beside it.
const KIND_LIST_WIDTH: f32 = 220.0;

/// A list narrower than this keeps its actions in the menu.
const LEAST_FOR_ACTIONS: f32 = 520.0;

impl ManagerWindow
{
    pub(super) fn mod_list_head(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry])
    {
        let on = entries.iter().filter(|entry| return entry.enabled).count();
        let is_wide = ui.available_width() >= LEAST_FOR_ACTIONS;
        let name = self.profile_label(&self.selected_profile).to_string();
        let about = match entries.len()
        {
            0 => "The game starts as it is".to_string(),
            all => format!("{on} of {all} mods on. A mod further down loads later, and its files win."),
        };
        page_head(ui, &name, &about, |ui| {
            self.list_menu(ui, entries.is_empty());
            if is_wide && !entries.is_empty()
            {
                self.scan_and_update(ui);
            }
        });
        if !entries.is_empty()
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                self.mod_search(ui);
                self.mod_filters(ui, on, entries.len());
            });
        }
    }

    /// What reads the mods' files and asks their sources for newer versions.
    /// From right to left.
    fn scan_and_update(&mut self, ui: &mut egui::Ui)
    {
        let newer = self.content.updates.as_ref().map_or(0, |badges| return badges.values().filter(|badge| return badge.own).count());
        ui.add_enabled_ui(!self.is_busy(), |ui| {
            if newer > 0
            {
                let text = if newer == 1 { "Update 1 mod".to_string() } else { format!("Update {newer} mods") };
                let button = labeled_button(ui, Icon::Reload, &text, Weight::Main);
                if button.on_hover_text("Look at a plan for every newer version, then apply it").clicked()
                {
                    self.plan_update_all();
                }
            }
            else if labeled_button(ui, Icon::Reload, "Check updates", Weight::Plain)
                .on_hover_text("Ask the source of each mod for a newer version")
                .clicked()
            {
                self.check_updates_now(ui.ctx());
            }
        });
    }

    fn list_menu(&mut self, ui: &mut egui::Ui, is_empty: bool)
    {
        let button = egui::Button::new("").frame(false).min_size(Vec2::splat(ICON_BUTTON_SIDE));
        let menu = egui::menu::menu_custom_button(ui, button, |ui| {
            ui.set_min_width(230.0);
            let offer = |ui: &mut egui::Ui, is_offered: bool, text: &str, hint: &str| {
                let is_clicked = ui.add_enabled(is_offered, egui::Button::new(text)).on_hover_text(hint).clicked();
                if is_clicked
                {
                    ui.close_menu();
                }
                return is_clicked;
            };
            if offer(ui, !is_empty, "Read the files again", "After you changed files of a mod yourself")
            {
                self.rescan_content();
            }
            if offer(ui, !is_empty, "Check for updates", "Ask the source of each mod for a newer version")
            {
                self.check_updates_now(ui.ctx());
            }
            if offer(ui, !is_empty, "Refresh names and pictures", "Read each package's own text again, and ask confirmed sources")
            {
                self.refresh_all_display_metadata(ui.ctx());
            }
            ui.separator();
            if offer(ui, !is_empty, "Add a divider", "A name over a part of the list. It starts at the top")
            {
                self.add_separator(0);
            }
            let hint = "Put the mods in the order that the catalog's and each mod's own rules ask for, and keep it in this profile";
            if offer(ui, !is_empty, "Solve the load order", hint)
            {
                self.solve_load_order();
            }
        });
        let menu = menu.response;
        let ink = if menu.hovered() || menu.has_focus() { colors(ui).text } else { colors(ui).muted };
        Icon::More.paint(ui.painter(), menu.rect.center(), ICON_SIDE, ink);
        menu.on_hover_text("More for the whole list");
    }

    /// The search. Ctrl+F gives it the keyboard, and Escape empties it.
    fn mod_search(&mut self, ui: &mut egui::Ui)
    {
        let width = (ui.available_width() - 545.0).clamp(NARROWEST_SEARCH, WIDEST_SEARCH);
        let hint = "Name, author, summary or id. Ctrl+F searches, Escape shows everything again";
        let field = search_field(ui, &mut self.filters.mod_text, width, Said::from("Search mods").now(hint));
        if ui.input_mut(|input| return input.consume_key(Modifiers::COMMAND, Key::F))
        {
            field.request_focus();
        }
    }

    fn mod_filters(&mut self, ui: &mut egui::Ui, on: usize, all: usize)
    {
        let status = &mut self.filters.mod_status;
        choice(ui, status, ModStatusFilter::All, "All", Some(all));
        choice(ui, status, ModStatusFilter::Enabled, "On", Some(on));
        choice(ui, status, ModStatusFilter::Disabled, "Off", Some(all.saturating_sub(on)));
        let is_scanned = self.content.index.is_some();
        // These two are the last of the head, so the rest of it can be put out of use.
        if !is_scanned
        {
            ui.disable();
        }
        toggle(ui, &mut self.filters.mod_conflicts, Icon::Warning, "Conflicts")
            .on_hover_text("Only mods that replace files of others, or whose files are replaced")
            .on_disabled_hover_text("The files of the mods are still being read");
        // A list box does not go to the next line by itself.
        let mut room = ui.available_size_before_wrap().x;
        if room < NARROWEST_KIND
        {
            ui.end_row();
            room = KIND_WIDTH;
        }
        self.kind_filter(ui, room.min(KIND_WIDTH));
    }

    /// One kind of content, or one of the user's own categories.
    fn kind_filter(&mut self, ui: &mut egui::Ui, width: f32)
    {
        let own: std::collections::BTreeSet<String> = self.mod_meta.values().flat_map(|meta| return meta.categories.iter().cloned()).collect();
        let picked = match (&self.filters.mod_category, &self.filters.mod_user_category)
        {
            (Some(kind), _) => kind.label(),
            (None, Some(own)) => own.clone(),
            (None, None) => "Any kind".to_string(),
        };
        let kinds = self.content_categories();
        // Which mods bring a kind is only known once their files are read.
        let brought = self.content.flags.as_ref().map(|flags| {
            return kinds.all().map(|kind| return (kind.clone(), flags.values().filter(|mod_flags| return mod_flags.brings(&kind)).count())).collect::<Vec<_>>();
        });
        let offered: Vec<(ContentCategory, Option<usize>)> = match brought
        {
            Some(counted) => counted.into_iter().filter(|(_, mods)| return *mods > 0).map(|(kind, mods)| return (kind, Some(mods))).collect(),
            None => kinds.all().map(|kind| return (kind, None)).collect(),
        };
        let list = picker("mod_kind").selected_text(picked).width(width).truncate();
        list.show_ui(ui, |ui| {
            let (kind, category) = (&mut self.filters.mod_category, &mut self.filters.mod_user_category);
            ui.set_min_width(KIND_LIST_WIDTH);
            ui.spacing_mut().item_spacing.y = 1.0;
            if counted_row(ui, "Any kind", None, kind.is_none() && category.is_none()).clicked()
            {
                (*kind, *category) = (None, None);
            }
            for (offered, mods) in offered
            {
                if counted_row(ui, &offered.label(), mods, kind.as_ref() == Some(&offered)).clicked()
                {
                    (*kind, *category) = (Some(offered), None);
                }
            }
            if !own.is_empty()
            {
                ui.separator();
                ui.label(theme::muted(ui, "My categories"));
            }
            for offered in own
            {
                if counted_row(ui, &offered, None, category.as_ref() == Some(&offered)).clicked()
                {
                    (*kind, *category) = (None, Some(offered));
                }
            }
        });
    }

    /// Take every filter off the list.
    pub(super) fn show_all_mods(&mut self)
    {
        self.filters.mod_text.clear();
        self.filters.mod_status = ModStatusFilter::All;
        self.filters.mod_category = None;
        self.filters.mod_conflicts = false;
        self.filters.mod_user_category = None;
    }
}
