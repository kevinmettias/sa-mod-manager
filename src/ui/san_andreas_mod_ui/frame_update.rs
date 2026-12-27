//! The per-frame update: theme, keyboard shortcuts, panel layout and throttled preference saving.

use eframe::egui;
use super::{Duration, Instant};
use crate::prelude::log_warn;
use super::super::preferences::UiPreferences;
use super::super::state::UiTab;
use egui::Key;
use super::SanAndreasModUi;

/// Throttle preference writes so dragging the window edge cannot flood the disk;
/// discrete changes (tab, profile, folder) still persist within this window.
pub(super) const PREF_SAVE_INTERVAL: Duration = Duration::from_secs(1);

pub(super) const TOOLBAR_HEIGHT: f32 = 34.0;

pub(super) const LEFT_PANEL_WIDTH: f32 = 190.0;

pub(super) const CENTER_PANEL_WIDTH: f32 = 560.0;

pub(super) const TAB_KEYS: [(Key, UiTab); 9] = [
    (Key::Num1, UiTab::Content),
    (Key::Num2, UiTab::Import),
    (Key::Num3, UiTab::Run),
    (Key::Num4, UiTab::Mods),
    (Key::Num5, UiTab::Telemetry),
    (Key::Num6, UiTab::Home),
    (Key::Num7, UiTab::Health),
    (Key::Num8, UiTab::Saves),
    (Key::Num9, UiTab::Game),
];

impl SanAndreasModUi
{
    /// Apply the chosen light/dark palette. Cheap to call each frame, and doing so
    /// keeps the window in sync the instant the toggle flips.
    pub(super) fn apply_theme(&self, ctx: &egui::Context)
    {
        let visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        ctx.set_visuals(visuals);
    }

    /// Keyboard access: Ctrl/Cmd+1..9 jump to a tab,
    /// Ctrl/Cmd+R reloads, and Escape dismisses the error banner. The confirm
    /// modal owns Escape/backdrop while it is open (see `confirm_modal`).
    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context)
    {
        use egui::{Key, Modifiers};
        let editing = ctx.memory(|memory| memory.focused().is_some());
        // When nothing is focused and no modal is up, Escape clears the banner.
        // Without one the key is left to the tab, where it closes a card.
        // While a field is focused, leave Escape to egui so it defocuses instead.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !editing
            && self.last_error.is_some()
            && self.pending_confirm.is_none()
            && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.last_error = None;
        }
        // Do not steal navigation/reload chords while the user is typing (Ctrl+R
        // would reload mid-edit) or while the modal should hold focus.
        if editing || self.pending_confirm.is_some()
        {
            return;
        }
        // Detail-pane tabs, matching the strip order in `detail_panel`.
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
        preferences.save();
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

impl eframe::App for SanAndreasModUi
{
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame)
    {
        self.apply_theme(context);
        self.handle_shortcuts(context);
        self.poll_task();
        self.poll_managed_launch();
        self.poll_vfs_launch();
        if self.capture.is_none()
        {
            self.maybe_auto_check_updates(context);
        }
        self.handle_file_drops(context);
        self.tick_pending_run_watcher();
        self.tick_save_watcher();
        self.follow_open_game();
        context.request_repaint_after(Duration::from_millis(250));
        context.request_repaint_after(crate::settings::pending_run_watch_interval());
        // MO2-style single-page shell: a top toolbar, a left filters column, the
        // mod list as the centre, a right tabbed detail pane, and a bottom status
        // bar. Only the tabs that are about the save and need the room (the map
        // and the checklist) take the whole window.
        egui::TopBottomPanel::top("toolbar").show(context, |ui| self.toolbar(ui));
        self.error_banner(context);
        self.unloaded_packages_banner(context);
        egui::TopBottomPanel::bottom("status")
            .exact_height(TOOLBAR_HEIGHT)
            .show(context, |ui| self.status_bar(ui));
        if self.tab.fills_window()
        {
            egui::CentralPanel::default().show(context, |ui| self.detail_panel(ui));
        }
        else
        {
            egui::SidePanel::left("filters")
                .resizable(true)
                .default_width(LEFT_PANEL_WIDTH)
                .show(context, |ui| self.filters_panel(ui));
            egui::SidePanel::right("detail")
                .resizable(true)
                .default_width(CENTER_PANEL_WIDTH)
                .show(context, |ui| self.detail_panel(ui));
            egui::CentralPanel::default().show(context, |ui| self.mods_center_panel(ui));
        }
        self.mod_details_window(context);
        self.save_editor_window(context);
        self.confirm_modal(context);
        self.update_plan_modal(context);
        self.managed_launch_modal(context);
        self.vault_choice_modal(context);
        self.persist_preferences_if_changed(context);
        self.tick_capture(context);
    }

    /// A final flush on close captures a resize made in the last throttle window.
    fn on_exit(&mut self)
    {
        if self.capture.is_none()
        {
            self.current_preferences().save();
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
    fn escape_reaches_the_tab(ui: &mut SanAndreasModUi) -> bool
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

    #[test]
    fn escape_clears_an_error_first_and_is_the_tabs_otherwise()
    {
        let root = crate::test_support::test_fixture_root("escape-key");
        let mut ui = SanAndreasModUi::new(root, UiPreferences::default());
        ui.last_error = Some("something failed".to_string());
        assert!(!escape_reaches_the_tab(&mut ui));
        assert_eq!(ui.last_error, None);
        assert!(escape_reaches_the_tab(&mut ui));
    }
}
