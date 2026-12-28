//! The per-frame update: theme, keyboard shortcuts, panel layout and throttled preference saving.

use eframe::egui;
use super::{Duration, Instant};
use crate::prelude::log_warn;
use super::super::preferences::UiPreferences;
use super::super::state::UiTab;
use egui::Key;
use super::ManagerWindow;
use super::graphics_memory::{give_back_unshown, give_focus_back, is_out_of_sight, keep_focus};

/// Throttle preference writes so dragging the window edge cannot flood the disk;
/// discrete changes (tab, profile, folder) still persist within this window.
pub(super) const PREF_SAVE_INTERVAL: Duration = Duration::from_secs(1);

const STATUS_HEIGHT: f32 = 30.0;

/// The part of the room beside the mods that the page about them starts with.
const PAGE_SHARE: f32 = 0.42;
const NARROWEST_PAGE: f32 = 420.0;

/// The keys that open a page, with Ctrl.
pub(crate) const TAB_KEYS: [(Key, UiTab); 12] = [
    (Key::Num1, UiTab::Content),
    (Key::Num2, UiTab::Import),
    (Key::Num3, UiTab::Run),
    (Key::Num4, UiTab::Mods),
    (Key::Num5, UiTab::Telemetry),
    (Key::Num6, UiTab::Home),
    (Key::Num7, UiTab::Health),
    (Key::Num8, UiTab::Saves),
    (Key::Num9, UiTab::Game),
    (Key::Num0, UiTab::Steam),
    (Key::L, UiTab::Completion),
    (Key::M, UiTab::Map),
];

impl ManagerWindow
{
    /// Keyboard access: Ctrl/Cmd+K opens the search, Ctrl/Cmd and a digit, L and M open
    /// a page, Ctrl/Cmd+R reloads, and Escape dismisses the error banner. The confirm
    /// modal owns Escape/backdrop while it is open (see `confirm_modal`).
    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context)
    {
        use egui::{Key, Modifiers};
        // The search opens from a field as well: it is where the hands already are.
        if self.can_find() && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::K))
        {
            if self.finder.is_open { self.finder.is_open = false } else { self.open_finder() }
        }
        // While it is open the other keys belong to it.
        if self.finder.is_open
        {
            return;
        }
        let editing = ctx.memory(|memory| memory.focused().is_some());
        // When nothing is focused and no modal is up, Escape clears the banner.
        // Without one the key is left to the tab, where it closes a card.
        // While a field is focused, leave Escape to egui so it defocuses instead.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !editing
            && self.last_error.is_some()
            && !self.is_asking()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.last_error = None;
        }
        // Do not steal navigation/reload chords while the user is typing (Ctrl+R
        // would reload mid-edit) or while the modal should hold focus.
        if editing || self.is_asking()
        {
            return;
        }
        for (key, tab) in TAB_KEYS
        {
            if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, key))
            {
                self.tab = tab;
            }
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::R))
        {
            self.refresh();
        }
    }

    /// Have the icons of the open game ready. The checklist and the map name the same.
    fn follow_game_icons(&mut self, context: &egui::Context)
    {
        if self.map_panel.icons_hidden
        {
            self.game_icons.put_away(context);
            return;
        }
        let listed = self.completion.checklist.as_ref().and_then(|checklist| return checklist.icons.as_ref());
        let mapped = || return self.map_panel.map.as_ref().and_then(|map| return map.icons.as_ref());
        self.game_icons.follow(context, &self.game_root(), listed.or_else(mapped));
    }

    /// Track the live window size and persist preferences at most once per
    /// interval, and only when something actually changed.
    pub(super) fn persist_preferences_if_changed(&mut self, ctx: &egui::Context)
    {
        let size = ctx.input(|input| input.screen_rect().size());
        self.window_size = [size.x, size.y];
        if self.capture.is_some() || self.save_panel.last_pref_save.elapsed() < PREF_SAVE_INTERVAL
        {
            return;
        }
        let preferences = self.current_preferences();
        let signature = preferences.signature();
        self.save_panel.last_pref_save = Instant::now();
        if signature == self.prefs_signature
        {
            return;
        }
        self.save_preferences(preferences);
        self.prefs_signature = signature;
    }

    /// Snapshot the session state that is worth remembering between runs.
    pub(super) fn current_preferences(&self) -> UiPreferences
    {
        return UiPreferences {
            game_root: self.inputs.game_root.clone(),
            profile: self.selected_profile.to_owned(),
            tab: self.tab.as_key().to_string(),
            dark_mode: self.dark_mode,
            width: self.window_size[0],
            height: self.window_size[1],
            views: self.views_to_keep(),
        };
    }
}

impl eframe::App for ManagerWindow
{
    fn raw_input_hook(&mut self, _context: &egui::Context, input: &mut egui::RawInput)
    {
        if let Some(capture) = &mut self.capture
        {
            capture.hold_pointer(input);
        }
    }

    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame)
    {
        give_back_unshown(frame);
        crate::theme::apply(context, self.dark_mode);
        self.handle_shortcuts(context);
        self.poll_task();
        self.poll_managed_launch();
        self.poll_vfs_launch();
        if self.capture.is_none()
        {
            self.renew_outdated_names(context);
            self.maybe_auto_check_updates(context);
        }
        self.handle_file_drops(context);
        self.tick_pending_run_watcher();
        self.tick_save_watcher();
        self.follow_open_game();
        self.ask_before_closing(context);
        self.watch_content(context);
        context.request_repaint_after(Duration::from_millis(250));
        context.request_repaint_after(crate::settings::pending_run_watch_interval());
        // A window that is drawn for a picture of it goes on in any case.
        if self.capture.is_none() && is_out_of_sight(context)
        {
            keep_focus(context);
            return;
        }
        give_focus_back(context);
        self.follow_game_icons(context);
        let colors = crate::theme::Colors::of(&context.style().visuals);
        self.toolbar(context);
        self.error_banner(context);
        self.unloaded_packages_banner(context);
        let bar = egui::Frame::new().fill(colors.surface).inner_margin(egui::Margin::symmetric(14, 0));
        egui::TopBottomPanel::bottom("status")
            .frame(bar)
            .exact_height(STATUS_HEIGHT)
            .show(context, |ui| self.status_bar(ui));
        self.navigation(context);
        let page = egui::Frame::new().fill(colors.window).inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 10 });
        if self.tab.is_beside_mods()
        {
            let room = context.available_rect().width();
            egui::SidePanel::right("detail")
                .frame(page)
                .resizable(true)
                .default_width((room * PAGE_SHARE).max(NARROWEST_PAGE))
                .width_range(NARROWEST_PAGE..=(room * 0.7).max(NARROWEST_PAGE))
                .show(context, |ui| self.detail_panel(ui));
            egui::CentralPanel::default().frame(page).show(context, |ui| self.mods_center_panel(ui));
        }
        else
        {
            egui::CentralPanel::default().frame(page).show(context, |ui| self.detail_panel(ui));
        }
        self.mod_details_window(context);
        self.save_editor_window(context);
        self.finder(context);
        self.confirm_modal(context);
        self.update_plan_modal(context);
        self.managed_launch_modal(context);
        self.vault_choice_modal(context);
        self.start_question(context);
        self.apply_review_dialog(context);
        self.leaving_question(context);
        self.persist_preferences_if_changed(context);
        self.map_panel.textures.let_go_unused();
        self.tick_capture(context);
    }

    /// A final flush on close captures a resize made in the last throttle window.
    fn on_exit(&mut self)
    {
        if self.capture.is_none()
        {
            self.save_preferences(self.current_preferences());
        }
        if let Err(reason) = self.map_panel.pins.flush()
        {
            log_warn!("{reason}");
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Press Escape for one frame; whether the tab still finds it afterwards.
    fn escape_reaches_the_tab(ui: &mut ManagerWindow) -> bool
    {
        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        let mut is_left = false;
        let input = egui::RawInput { events: vec![escape], ..Default::default() };
        let _ = egui::Context::default().run(input, |context| {
            ui.handle_shortcuts(context);
            is_left = context.input(|input| return input.key_pressed(egui::Key::Escape));
        });
        return is_left;
    }

    /// Press a key with Ctrl for one frame.
    fn press_with_ctrl(ui: &mut ManagerWindow, key: egui::Key)
    {
        let modifiers = egui::Modifiers { ctrl: true, command: true, ..egui::Modifiers::NONE };
        let event = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        let input = egui::RawInput { events: vec![event], modifiers, ..Default::default() };
        let _ = egui::Context::default().run(input, |context| ui.handle_shortcuts(context));
    }

    #[test]
    fn the_search_opens_with_its_key_and_keeps_the_others_to_itself()
    {
        let root = crate::test_support::test_fixture_root("finder-key");
        let mut ui = ManagerWindow::new(root, UiPreferences::default());
        ui.tab = UiTab::Home;
        press_with_ctrl(&mut ui, egui::Key::K);
        assert!(ui.finder.is_open);
        press_with_ctrl(&mut ui, egui::Key::M);
        assert!(ui.tab == UiTab::Home, "no page changes behind the search");
        press_with_ctrl(&mut ui, egui::Key::K);
        assert!(!ui.finder.is_open);
        press_with_ctrl(&mut ui, egui::Key::M);
        assert!(ui.tab == UiTab::Map);
        ui.save_editor.open = true;
        press_with_ctrl(&mut ui, egui::Key::K);
        assert!(!ui.finder.is_open, "not over the edits of a save");
    }

    #[test]
    fn escape_clears_an_error_first_and_is_the_tabs_otherwise()
    {
        let root = crate::test_support::test_fixture_root("escape-key");
        let mut ui = ManagerWindow::new(root, UiPreferences::default());
        ui.last_error = Some("something failed".to_string());
        assert!(!escape_reaches_the_tab(&mut ui));
        assert_eq!(ui.last_error, None);
        assert!(escape_reaches_the_tab(&mut ui));
    }
}
