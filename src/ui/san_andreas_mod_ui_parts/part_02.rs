/// UI defaults and panel dimensions for the main window.
const DEFAULT_KEEP_VERSIONS: usize = 3;
const SECS_PER_MINUTE: u64 = 60;
const TOOLBAR_HEIGHT: f32 = 34.0;
const LEFT_PANEL_WIDTH: f32 = 190.0;
const CENTER_PANEL_WIDTH: f32 = 560.0;
const EVENT_HISTORY_LIMIT: usize = 200;

impl SanAndreasModUi
{
    pub(super) fn new(game_root: PathBuf, preferences: UiPreferences) -> Self
    {
        let selected_profile = if preferences.profile.trim().is_empty() {
            "default".to_string()
        } else {
            preferences.profile.trim().to_string()
        };
        let mut ui = Self {
            inputs: UiInputs {
                game_root: game_root.display().to_string(),
                variant: String::new(),
                import_path: String::new(),
                deep_inspect: false,
                archive_password: String::new(),
                include_all_options: false,
                profiles: ProfileInputs {
                    new: String::new(),
                    copy: String::new(),
                    rename: String::new(),
                    variant: String::new(),
                    adopt: String::new(),
                },
                launch_args: String::new(),
                launch_executable: String::new(),
                save: SaveInputs {
                    query: String::new(),
                    mode: String::new(),
                    root_input: String::new(),
                    backup_dir_input: String::new(),
                    retention_input: String::new(),
                    new_set: String::new(),
                },
                adopt_activate: false,
                adopt_merge: false,
                skip_pattern: String::new(),
                ignore_pattern: String::new(),
                dev_link_target: String::new(),
                artifact_provider: "input-lab".to_string(),
                artifact_format: String::new(),
                winner_pattern: String::new(),
                winner_mod: String::new(),
                patch: ProfilePatchInputs {
                    target: String::new(),
                    operation: "set-key".to_string(),
                    match_text: String::new(),
                    line: String::new(),
                    key: String::new(),
                    value: String::new(),
                    section: String::new(),
                },
                preset: PresetInputs {
                    target: String::new(),
                    from: String::new(),
                    only: String::new(),
                    plan: String::new(),
                },
                oiv: OivInputs {
                    mod_id: String::new(),
                    archive: "update/update.rpf".to_string(),
                    destination: String::new(),
                    all_files: false,
                },
            },
            selected_profile,
            status: String::new(),
            state: UiState::default(),
            tab: preferences.tab(),
            pending_journal: None,
            pending_runs: Vec::new(),
            game_child: None,
            active_run: None,
            recovery_focus_applied: false,
            last_pending_watch: Instant::now(),
            readme_proposals: Vec::new(),
            summaries: PanelSummaries {
                analysis: None,
                steam_intercept: None,
                environment_verify: None,
                preflight: None,
                reconstruction: None,
                baseline: None,
                run_plan: None,
            },
            mod_root_edits: BTreeMap::new(),
            telemetry: TelemetrySummary::default(),
            telemetry_search: String::new(),
            filters: UiFilters {
                telemetry_kind: "all".to_string(),
                mod_text: String::new(),
                mod_status: ModStatusFilter::default(),
                mod_category: None,
                mod_conflicts: false,
                mod_user_category: None,
            },
            last_error: None,
            pending_confirm: None,
            update: UpdatePanelState {
                plan: None,
                plan_title: String::new(),
                keep_versions: DEFAULT_KEEP_VERSIONS,
                scope: crate::settings::update_check_scope().to_string(),
                on_start: crate::settings::update_check_on_start(),
                interval_minutes: crate::settings::update_check_interval()
                    .map(|interval| interval.as_secs() / SECS_PER_MINUTE)
                    .unwrap_or(0),
                stop_on_error: crate::settings::update_stop_on_error(),
                progress: None,
                status: None,
                last_batch: None,
                batches: Vec::new(),
                last_check: None,
                auto_check_started: false,
            },
            environment: None,
            environment_progress: None,
            nexus_key_input: String::new(),
            launch: LaunchState {
                pending_managed: None,
                managed: None,
                vfs: None,
                last_outcome: None,
            },
            pending_vault_choice: None,
            save_panel: SavePanelState {
                launch: LaunchSaveSet::default(),
                sessions: Vec::new(),
                sets: Vec::new(),
                detail: None,
                diff_from: None,
                diff_to: None,
                diff_report: None,
                sessions_checked: false,
                policy: None,
                files: Vec::new(),
                snapshots: Vec::new(),
                force_restore: false,
                provenance: Vec::new(),
                last_pref_save: Instant::now(),
            },
            vfs_accept_writes: false,
            allow_cloud: false,
            completion_gate: None,
            task: None,
            dark_mode: preferences.dark_mode,
            profile_panel: ProfilePanelState {
                root_target_edits: BTreeMap::new(),
                configs: None,
                activate: false,
                title_edit: String::new(),
                description_edit: String::new(),
                display_loaded_for: String::new(),
            },
            content: UiContentView {
                index: None,
                overwrite: None,
                game_compat: None,
                updates: None,
                category: None,
                search: String::new(),
                conflicts_only: false,
            },
            modloader_priorities: None,
            overwrite_files: Vec::new(),
            modloader_log: None,
            cleo_diagnostics: None,
            doctor: None,
            doctor_show_suppressed: false,
            pending_fetch: None,
            preflight_blocked: false,
            preset_diff: None,
            conflict_report: None,
            force_preflight: false,
            adopt_report: None,
            bootstrap_report: None,
            trash_batches: Vec::new(),
            trash_checked: false,
            force_trash_restore: false,
            state_backups: Vec::new(),
            state_backups_checked: false,
            state_backup_selected: String::new(),
            mod_meta: BTreeMap::new(),
            display_records: BTreeMap::new(),
            thumbnails: ThumbnailCache::default(),
            modloader_overrides: BTreeMap::new(),
            separators: Vec::new(),
            collapsed_separators: BTreeSet::new(),
            separator_edit: None,
            executables: Vec::new(),
            selected_run_target: 0,
            new_tool_name: String::new(),
            new_tool_path: String::new(),
            new_tool_args: String::new(),
            mod_info: None,
            window_size: preferences.window_size(),
            prefs_signature: String::new(),
        };
        ui.refresh();
        // A changed game version re-evaluates every mod's compatibility now,
        // instead of waiting for the next manual content scan.
        if let Ok(refresh) = refresh_game_version(&ui.game_root())
            && refresh.changed
        {
            let evaluated = evaluate_all_game_compat(&ui.game_root(), &refresh.info);
            let count = evaluated.len();
            if count > 0
            {
                ui.content.game_compat = Some(evaluated.into_iter().collect());
            }
            ui.status = match refresh.previous_display
            {
                Some(previous) => format!(
                    "game updated from {previous} to {}; compatibility re-evaluated for \
                     {count} mod(s)",
                    refresh.info.display
                ),
                None =>
                {
                    format!(
                        "game version {} recorded; compatibility evaluated for {count} mod(s)",
                        refresh.info.display
                    )
                }
            };
            ui.persist_badge_cache();
        }
        if crate::settings::save_auto_recover()
        {
            match recover_save_sessions(&ui.game_root())
            {
                Ok(reports) if !reports.is_empty() =>
                {
                    ui.status = format!(
                        "recovered {} interrupted save session(s)",
                        reports.len()
                    );
                }
                Ok(_) => {}
                Err(err) =>
                {
                    ui.last_error = Some(format!(
                        "automatic save-session recovery failed: {err}"
                    ));
                }
            }
        }
        if let Some(session) = active_session(&ui.game_root())
        {
            ui.status = format!(
                "interrupted save session {} is pending; run `saves session recover`",
                session.session_id
            );
        }
        // Baseline the signature against the state that survived `refresh` (which
        // may have replaced a stale saved profile), so the first frame does not
        // rewrite an unchanged file.
        ui.prefs_signature = ui.current_preferences().signature();
        return ui;
    }

    pub(super) fn game_root(&self) -> PathBuf
    {
        let trimmed_root = self.inputs.game_root.trim();
        return PathBuf::from(trimmed_root);
    }

    pub(super) fn refresh(&mut self)
    {
        match self.reload_state()
        {
            Ok(()) => {
                self.status = self
                    .pending_cleanup_summary()
                    .unwrap_or_else(|| "ready".to_string());
            }
            Err(err) => self.status = err.to_string(),
        }
    }

    /// Follow the picker to `profile` after an action that created, copied,
    /// renamed or deleted one, and reload everything profile-scoped for it.
    /// The action's own reload ran under the old selection, which may no
    /// longer exist; without this the UI would hold another profile's mods,
    /// separators and ModLoader overrides under the new name. The action's
    /// status message is kept.
    pub(super) fn select_profile_after_action(&mut self, profile: String)
    {
        self.selected_profile = profile;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }

    pub(super) fn reload_state(&mut self) -> Result<(), AppError>
    {
        let state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        if !state
            .profiles
            .iter()
            .any(|name| name == &self.selected_profile)
        {
            let active = read_active_profile(&self.game_root());
            self.selected_profile = if state.profiles.iter().any(|name| name == &active)
            {
                active
            }
            else
            {
                state
                    .profiles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "default".to_string())
            };
            self.state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        }
        else
        {
            self.state = state;
        }
        self.refresh_pending_runs();
        self.telemetry =
            load_telemetry_summary(&self.game_root(), self.pending_runs.len()).unwrap_or_default();
        // Any edit that reloads state (toggle, reorder, import, profile switch)
        // can change what materializes, so drop the cached content index; the
        // viewer re-scans on demand.
        self.content.index = None;
        self.content.updates = None;
        // Overwrite/compat badges come from the per-profile revision cache (or a
        // cheap recompute), so they never wait for a manual content scan.
        self.refresh_badge_caches();
        self.modloader_priorities = None;
        self.overwrite_files = Vec::new();
        self.modloader_log = None;
        self.cleo_diagnostics = None;
        // The environment's staleness depends on the profile; re-read it on the
        // next Play-tab visit rather than trusting a pre-edit status.
        self.environment = None;
        self.executables = read_executables(&state_directory(&self.game_root()));
        // Save-set names feed the per-launch picker; re-read with the rest of
        // the profile state so an external create/branch shows up.
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.mod_meta = read_mod_meta(&state_directory(&self.game_root()));
        self.display_records = read_display_meta(&state_directory(&self.game_root()));
        self.thumbnails.retain_existing();
        if self.profile_panel.display_loaded_for != self.selected_profile
        {
            let display = self
                .state
                .profile_displays
                .get(&self.selected_profile)
                .cloned()
                .unwrap_or_default();
            self.profile_panel.title_edit = display.title.unwrap_or_default();
            self.profile_panel.description_edit = display.description.unwrap_or_default();
            self.profile_panel.display_loaded_for = self.selected_profile.clone();
        }
        self.separators =
            read_separators(&state_directory(&self.game_root()), &self.selected_profile);
        self.modloader_overrides =
            read_modloader_overrides(&state_directory(&self.game_root()), &self.selected_profile);
        // Keep the run-target selection in range if a tool was removed elsewhere.
        if self.selected_run_target > self.executables.len()
        {
            self.selected_run_target = 0;
        }
        return Ok(());
    }

    pub(super) fn run_action(
        &mut self,
        success_message: &str,
        action: impl FnOnce(&Path) -> Result<(), AppError>,
    )
    {
        let result = action(&self.game_root());
        let status_result = result.map(|_| success_message.to_string());
        self.set_action_result(success_message, status_result);
    }

    pub(super) fn set_action_result(
        &mut self,
        success_message: &str,
        result: Result<String, AppError>,
    )
    {
        match result
        {
            Ok(detail) => {
                self.last_error = None;
                self.status = if detail == success_message {
                    success_message.to_string()
                } else {
                    format!("{success_message}: {detail}")
                };
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Surface an error both transiently (status bar) and persistently (a
    /// dismissible banner), so it is not lost the moment the next status arrives.
    pub(super) fn record_error(&mut self, err: AppError)
    {
        let text = err.to_string();
        self.status = text.clone();
        self.last_error = Some(text);
    }

    /// Start a long-running operation off the UI thread. Only one runs at a time;
    /// the worker wakes the UI via `request_repaint` when it finishes.
    pub(super) fn spawn_task(
        &mut self,
        ctx: &egui::Context,
        label: &str,
        // rust-closure: allow: the worker closure crosses the thread::spawn boundary
        // rust-lifetime: allow: thread::spawn owns the closure after this stack frame returns
        work: impl FnOnce() -> TaskResult + Send + 'static,
    )
    {
        if self.task.is_some()
        {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = work();
            if sender.send(result).is_err()
            {
                log_warn!("background task finished after its receiver was dropped");
            }
            ctx.request_repaint();
        });
        self.last_error = None;
        self.status = format!("working: {label}…");
        self.task = Some(BackgroundTask {
            label: label.to_string(),
            receiver,
        });
    }

    pub(super) fn poll_task(&mut self)
    {
        let Some(task) = self.task.as_ref() else {
            return;
        };
        match task.receiver.try_recv()
        {
            Ok(result) => {
                self.task = None;
                self.apply_task_result(result);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.task = None;
                self.record_error(AppError::Tool(
                    "background task ended unexpectedly".to_string(),
                ));
            }
        }
    }

    fn apply_task_result(&mut self, result: TaskResult)
    {
        match result
        {
            TaskResult::Import(result) => self.set_action_result(
                "imported package",
                result.map(|_| "imported package".into()),
            ),
            TaskResult::Analyze(result) => self.apply_analysis(result.map(|report| *report)),
            TaskResult::Play(result) => self.apply_play(result),
            TaskResult::UpdateCheck(result) => self.apply_update_check(result),
            TaskResult::UpdateApply(result) => self.apply_update_apply(result),
            TaskResult::EnvironmentBuilt(result) => self.apply_environment_built(result),
            TaskResult::EnvironmentVerified(result) => {
                self.apply_environment_verified(result)
            }
            TaskResult::EnvironmentLaunched(result) => {
                self.apply_environment_launched(result)
            }
            TaskResult::DisplayRefreshed(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "metadata: {} refreshed, {} skipped, {} error(s)",
                            report.refreshed.len(),
                            report.skipped.len(),
                            report.errors.len()
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
            TaskResult::VortexImported(result) => match result
            {
                Ok(report) => {
                    if let Err(err) = self.reload_state()
                    {
                        self.record_error(err);
                    }
                    else
                    {
                        self.status = format!(
                            "Vortex: {} imported, {} skipped, {} failed",
                            report.imported, report.skipped, report.failed
                        );
                    }
                }
                Err(err) => self.record_error(err),
            },
        }
    }

    pub(super) fn is_busy(&self) -> bool
    {
        return self.task.is_some();
    }

    pub(super) fn task_label(&self) -> Option<&str>
    {
        return self.task.as_ref().map(|task| task.label.as_str());
    }

    /// Queue a destructive action for modal confirmation instead of running it.
    pub(super) fn request_confirm(&mut self, pending_confirm: PendingConfirm)
    {
        self.pending_confirm = Some(pending_confirm);
    }

    pub(super) fn run_confirmed_action(&mut self, action: ConfirmAction)
    {
        match action
        {
            ConfirmAction::RemoveMod(mod_id) => self.remove_mod_from_profile(&mod_id),
            ConfirmAction::RemoveLibraryMod(mod_id) => self.remove_mod_from_library(&mod_id),
            ConfirmAction::RestoreSave(snapshot) => self.restore_save_snapshot_now(&snapshot),
            ConfirmAction::PruneModloaderProfiles => self.prune_modloader_profiles(),
            ConfirmAction::CleanSelectedRun => self.cleanup_pending_run(),
            ConfirmAction::CleanRunRecord(record) => self.cleanup_pending_run_record(record),
            ConfirmAction::CleanFinishedRuns => self.cleanup_stale_pending_runs(),
            ConfirmAction::DeleteProfile(name) => self.delete_selected_profile(&name),
            ConfirmAction::RestoreTrash(name) => self.restore_trash_batch(&name),
            ConfirmAction::RestoreStateBackup(id) => self.restore_state_backup_now(&id),
            ConfirmAction::EmptyTrash => self.empty_trash_now(),
            ConfirmAction::RecoverInstall => self.recover_install_now(),
            ConfirmAction::RollbackMod { mod_id, key } => {
                self.rollback_mod_now(&mod_id, &key)
            }
            ConfirmAction::DeleteEnvironment(profile) => {
                self.delete_environment_now(&profile)
            }
            ConfirmAction::UnlinkDevPackage(id) => {
                self.unlink_dev_package_now(&id)
            }
            ConfirmAction::RollbackUpdateBatch(batch_id) => {
                self.rollback_update_batch_now(&batch_id)
            }
            ConfirmAction::DetectUpdateSources => self.detect_all_update_sources_now(),
            ConfirmAction::RecoverSaveSessions => self.recover_save_sessions_now(),
        }
    }
}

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
