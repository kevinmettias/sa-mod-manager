//! The per-frame update: theme, keyboard shortcuts, panel layout and throttled preference saving.

use eframe::egui;
use super::{Duration, Instant};
use crate::prelude::log_warn;
use super::super::preferences::UiPreferences;
use super::super::state::UiTab;
use super::super::views::take_find_key;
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

/// So long after the pointer moved somebody may still be about to click, in seconds.
const STILL_REACHING: f32 = 2.0;

/// The keys that open a page, with Ctrl.
pub(crate) const TAB_KEYS: [(Key, UiTab); 14] = [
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
    (Key::H, UiTab::Bytes),
    (Key::E, UiTab::Memory),
];

/// Whether the player is on the way to click on something in the window. A pointer that
/// was left lying on it is no reason to wait.
fn is_reaching(input: &egui::InputState) -> bool
{
    return input.pointer.has_pointer() && input.pointer.time_since_last_movement() < STILL_REACHING;
}

impl ManagerWindow
{
    /// Keyboard access: Ctrl/Cmd+K opens the search, Ctrl/Cmd and a digit, L, M, H and E open
    /// a page, Ctrl/Cmd+R reloads, Ctrl/Cmd+B turns the window into the small one beside
    /// the game and back, Ctrl/Cmd+G goes back to the running game, and Escape dismisses the
    /// error banner. The confirm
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
        if self.save_editor.open || self.mod_info.is_some()
        {
            take_find_key(ctx, !self.save_editor.open || self.is_asking());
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
        if self.game_watch.now().is_some() && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::G))
        {
            self.go_back_to_game();
        }
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::B))
        {
            if self.beside_game.is_open() { self.leave_beside_game(ctx, None) } else { self.go_beside_game(ctx) }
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

    /// Let the checklist count its distances from the player while the game runs, as the
    /// map does. That is known by whoever draws the map, so its pages ask here too.
    pub(super) fn follow_where_the_player_is(&mut self, context: &egui::Context)
    {
        let is_running = self.is_game_running() || self.capture.is_some();
        // A route is told of there too, and goes on with every save.
        let has_news = is_running || self.map_panel.route.is_some();
        if has_news && self.tab == UiTab::Completion && self.completion.checklist.is_some()
        {
            self.follow_map(context);
        }
        let map = self.map_panel.map.as_ref().filter(|_| return is_running);
        let live = map.and_then(|map| return map.model.players.iter().find(|player| return player.is_live));
        let live = live.map(|player| return player.world);
        // The nearest changes places while they drive, and nobody can click on a list that does.
        let is_reaching = live.is_some() && context.input(|input| return is_reaching(input));
        if !is_reaching || !self.completion.is_counted_live()
        {
            self.completion.stand_at(live);
        }
        // Nobody asks the game while its map is not looked at: what was counted last holds.
        let counts = self.map_panel.live.counts().filter(|_| return is_running);
        if counts.is_some() || !is_running
        {
            self.save_source.count_along(counts);
        }
    }

    /// Track the live window size and persist preferences at most once per
    /// interval, and only when something actually changed.
    pub(super) fn persist_preferences_if_changed(&mut self, ctx: &egui::Context)
    {
        let (size, maximized) = ctx.input(|input| return (input.screen_rect().size(), input.viewport().maximized));
        if self.beside_game.is_open()
        {
            self.beside_game.take_size(size);
        }
        else
        {
            self.take_window_shape(size, maximized);
        }
        if self.capture.is_some() || self.save_panel.last_pref_save.elapsed() < PREF_SAVE_INTERVAL
        {
            return;
        }
        let preferences = self.current_preferences();
        self.save_panel.last_pref_save = Instant::now();
        if preferences.signature() == self.kept_preferences.signature()
        {
            return;
        }
        self.save_preferences(preferences.clone());
        self.kept_preferences = preferences;
    }

    /// Whether the window fills the screen, and its size when it does not. The size of a
    /// window that fills the screen is the screen's: kept as its own, the next start
    /// opened a window as large as the screen that was not maximized, and Windows put it
    /// down and to the right, partly off the screen.
    pub(super) fn take_window_shape(&mut self, size: egui::Vec2, maximized: Option<bool>)
    {
        if let Some(maximized) = maximized
        {
            self.is_maximized = maximized;
        }
        if !self.is_maximized
        {
            self.window_size = [size.x, size.y];
        }
    }

    /// Snapshot the session state that is worth remembering between runs.
    pub(super) fn current_preferences(&self) -> UiPreferences
    {
        // The small window beside a game is no way to begin the next time.
        let (tab, [width, height]) = self.beside_game.whole().unwrap_or((self.tab, self.window_size));
        return UiPreferences {
            game_root: self.inputs.game_root.clone(),
            profile: self.selected_profile.to_owned(),
            tab: tab.as_key().to_string(),
            dark_mode: self.dark_mode,
            short_hints: self.short_hints,
            width,
            height,
            maximized: self.beside_game.was_maximized().unwrap_or(self.is_maximized),
            beside_game: self.beside_game.look,
            views: self.views_to_keep(),
            downloads_folder: self.import.downloads.folder.clone(),
            keep_versions: self.update.keep_versions,
        };
    }
}

impl eframe::App for ManagerWindow
{
    fn raw_input_hook(&mut self, context: &egui::Context, input: &mut egui::RawInput)
    {
        if let Some(capture) = &mut self.capture
        {
            capture.hold_pointer(context, input);
        }
    }

    fn update(&mut self, context: &egui::Context, frame: &mut eframe::Frame)
    {
        give_back_unshown(frame);
        crate::theme::apply(context, self.dark_mode);
        crate::views::hint::say_names_only(context, self.short_hints);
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
        self.advance_imports(context);
        self.tick_pending_run_watcher();
        self.tick_save_watcher(context);
        self.follow_open_game();
        self.end_cut_off_play(context);
        self.ask_before_closing(context);
        self.watch_content(context);
        let pause = self.beat.next(Instant::now(), crate::settings::pending_run_watch_interval());
        context.request_repaint_after(pause);
        self.tick_phone_map(context);
        // A window that is drawn for a picture of it goes on in any case.
        if self.capture.is_none() && is_out_of_sight(context)
        {
            keep_focus(context);
            // Hidden behind the game or the taskbar for a while: let go of the map's tiles
            // and the thumbnails so the game has the memory and the graphics card's room.
            self.map_panel.textures.let_go_unused();
            self.thumbnails.let_go_unused();
            return;
        }
        give_focus_back(context);
        if self.capture.is_none()
        {
            self.coming_forward.step(context);
        }
        self.follow_game_icons(context);
        self.map_panel.flight.let_go_unseen(context);
        if self.capture.is_none()
        {
            let root = self.game_root();
            self.memory.listen(context, &root);
        }
        self.follow_where_the_player_is(context);
        self.leave_beside_game_when_needed(context);
        if self.beside_game.is_open()
        {
            self.error_banner(context);
            self.minimized_game_notice(context);
            self.beside_game_page(context);
            self.phone_card(context);
            self.persist_preferences_if_changed(context);
            self.map_panel.textures.let_go_unused();
            self.thumbnails.let_go_unused();
            self.tick_capture(context);
            return;
        }
        let colors = crate::theme::Colors::of(&context.style().visuals);
        self.toolbar(context);
        self.error_banner(context);
        self.unloaded_packages_banner(context);
        self.minimized_game_notice(context);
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
        self.phone_card(context);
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
        self.thumbnails.let_go_unused();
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
    fn its_key_opens_the_small_window_and_leads_back_to_the_page_before()
    {
        let root = crate::test_support::test_fixture_root("beside-game-key");
        let mut ui = ManagerWindow::new(root, UiPreferences::default());
        (ui.tab, ui.window_size) = (UiTab::Saves, [1500.0, 950.0]);
        press_with_ctrl(&mut ui, egui::Key::B);
        assert!(ui.beside_game.is_open());
        let kept = ui.current_preferences();
        assert_eq!((kept.tab.as_str(), kept.window_size()), (UiTab::Saves.as_key(), [1500.0, 950.0]), "the next start opens the whole window");
        press_with_ctrl(&mut ui, egui::Key::B);
        assert!(!ui.beside_game.is_open());
        assert!(ui.tab == UiTab::Saves);
    }

    #[test]
    fn a_window_that_fills_the_screen_opens_so_again_and_keeps_its_own_size_for_after()
    {
        // The size of the maximized window was kept as its own; the next start
        // opened a window as large as the screen, not maximized, and partly off it.
        let root = crate::test_support::test_fixture_root("maximized-window");
        let mut ui = ManagerWindow::new(root, UiPreferences { maximized: false, ..UiPreferences::default() });
        ui.take_window_shape(egui::vec2(1300.0, 820.0), Some(false));
        ui.take_window_shape(egui::vec2(2560.0, 1417.0), Some(true));
        let kept = ui.current_preferences();
        assert!(kept.maximized);
        assert_eq!(kept.window_size(), [1300.0, 820.0], "the size it goes back to");
        ui.take_window_shape(egui::vec2(2560.0, 1417.0), None);
        assert_eq!(ui.current_preferences().window_size(), [1300.0, 820.0], "a frame that does not say keeps what was known");
        ui.take_window_shape(egui::vec2(1200.0, 800.0), Some(false));
        let kept = ui.current_preferences();
        assert!(!kept.maximized);
        assert_eq!(kept.window_size(), [1200.0, 800.0]);
    }

    #[test]
    fn whatever_needs_another_page_gets_the_whole_window()
    {
        let root = crate::test_support::test_fixture_root("beside-game-page");
        let mut ui = ManagerWindow::new(root, UiPreferences::default());
        press_with_ctrl(&mut ui, egui::Key::B);
        press_with_ctrl(&mut ui, egui::Key::M);
        ui.leave_beside_game_when_needed(&egui::Context::default());
        assert!(!ui.beside_game.is_open());
        assert!(ui.tab == UiTab::Map, "and that page is the one that opens");
    }

    #[test]
    fn the_list_waits_only_for_a_pointer_that_moves()
    {
        let context = egui::Context::default();
        let reaching_at = |time: f64, events: Vec<egui::Event>| {
            let _ = context.run(egui::RawInput { time: Some(time), events, ..Default::default() }, |_| {});
            return context.input(is_reaching);
        };
        assert!(!reaching_at(10.0, Vec::new()), "it is nowhere on the window");
        // Egui takes it for a movement once it has seen a few places in a row.
        for (time, across) in [(20.0, 50.0), (20.02, 60.0), (20.04, 70.0), (20.06, 80.0)]
        {
            reaching_at(time, vec![egui::Event::PointerMoved(egui::pos2(across, 50.0))]);
        }
        assert!(reaching_at(21.0, Vec::new()));
        assert!(!reaching_at(23.0, Vec::new()), "it was left lying there");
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
