/// UI defaults and panel dimensions for the main window.
const DEFAULT_KEEP_VERSIONS: usize = 3;
const SECS_PER_MINUTE: u64 = 60;
const TOOLBAR_HEIGHT: f32 = 34.0;
const LEFT_PANEL_WIDTH: f32 = 190.0;
const CENTER_PANEL_WIDTH: f32 = 560.0;
const EVENT_HISTORY_LIMIT: usize = 200;
include!("part_02_impl_01.rs");
include!("part_02_impl_02.rs");
include!("part_02_impl_03.rs");
include!("part_02_impl_04.rs");
include!("part_02_impl_05.rs");
include!("part_02_impl_06.rs");
include!("part_02_impl_07.rs");
include!("part_02_impl_08.rs");
include!("part_02_impl_09.rs");
include!("part_02_impl_10.rs");
include!("part_02_impl_11.rs");
include!("part_02_impl_12.rs");
include!("part_02_impl_13.rs");
include!("part_02_impl_14.rs");
include!("part_02_impl_15.rs");

impl SanAndreasModUi
{
    /// Apply the chosen light/dark palette. Cheap to call each frame, and doing so
    /// keeps the window in sync the instant the toggle flips.
    fn apply_theme(&self, ctx: &egui::Context)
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
    fn handle_shortcuts(&mut self, ctx: &egui::Context)
    {
        use egui::{Key, Modifiers};
        let editing = ctx.memory(|memory| memory.focused().is_some());
        // When nothing is focused and no modal is up, Escape clears the banner.
        // While a field is focused, leave Escape to egui so it defocuses instead.
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !editing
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
        const TAB_KEYS: [(Key, UiTab); 9] = [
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
    fn persist_preferences_if_changed(&mut self, ctx: &egui::Context)
    {
        let size = ctx.input(|input| input.screen_rect().size());
        self.window_size = [size.x, size.y];
        if self.save_panel.last_pref_save.elapsed() < PREF_SAVE_INTERVAL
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
    fn current_preferences(&self) -> UiPreferences
    {
        return UiPreferences {
            game_root: self.inputs.game_root.clone(),
            profile: self.selected_profile.to_owned(),
            tab: self.tab.as_key().to_string(),
            dark_mode: self.dark_mode,
            width: self.window_size[0],
            height: self.window_size[1],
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
        self.maybe_auto_check_updates(context);
        self.handle_file_drops(context);
        self.tick_pending_run_watcher();
        context.request_repaint_after(crate::settings::pending_run_watch_interval());
        // MO2-style single-page shell: a top toolbar, a left filters column, the
        // mod list as the always-visible centre, a right tabbed detail pane, and a
        // bottom status bar — no full-page tab switching.
        egui::TopBottomPanel::top("toolbar").show(context, |ui| self.toolbar(ui));
        self.error_banner(context);
        egui::TopBottomPanel::bottom("status")
            .exact_height(TOOLBAR_HEIGHT)
            .show(context, |ui| self.status_bar(ui));
        egui::SidePanel::left("filters")
            .resizable(true)
            .default_width(LEFT_PANEL_WIDTH)
            .show(context, |ui| self.filters_panel(ui));
        egui::SidePanel::right("detail")
            .resizable(true)
            .default_width(CENTER_PANEL_WIDTH)
            .show(context, |ui| self.detail_panel(ui));
        egui::CentralPanel::default().show(context, |ui| self.mods_center_panel(ui));
        self.mod_details_window(context);
        self.confirm_modal(context);
        self.update_plan_modal(context);
        self.managed_launch_modal(context);
        self.vault_choice_modal(context);
        self.persist_preferences_if_changed(context);
    }

    /// A final flush on close captures a resize made in the last throttle window.
    fn on_exit(&mut self)
    {
        self.current_preferences().save();
    }
}

fn load_telemetry_summary(
    game_root: &Path,
    pending_cleanup: usize,
) -> Result<TelemetrySummary, AppError>
{
    let state_root = state_directory(game_root);
    let mut summary = TelemetrySummary {
        pending_cleanup,
        ..TelemetrySummary::default()
    };
    load_import_telemetry(&state_root, &mut summary)?;
    load_journal_telemetry(&state_root, &mut summary)?;
    summary.recent_events.sort_by(|left, right| {
        right.created_unix
            .cmp(&left.created_unix)
            .then_with(|| left.title.cmp(&right.title))
    });
    summary.recent_events.truncate(EVENT_HISTORY_LIMIT);
    summary.mod_history.sort_by(|left, right| {
        right.last_seen_unix
            .cmp(&left.last_seen_unix)
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(summary);
}

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
