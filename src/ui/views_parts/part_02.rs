/// The update progress bar reserves 120 px.
const PROGRESS_BAR_WIDTH: f32 = 120.0;

/// Conflict pairs the center panel lists before pointing at the CLI for the
/// rest; a 160-file profile can have dozens of distinct pairs.
const CONFLICT_PAIR_ROWS_SHOWN: usize = 20;

/// Whether a provider row already has a recorded choice.
enum ChoiceDecision
{
    Recorded,
    Pending,
}

impl ChoiceDecision
{
    fn is_recorded(self) -> bool
    {
        return matches!(self, ChoiceDecision::Recorded);
    }
}

impl SanAndreasModUi
{
    /// The left filters column (MO2's Categories/filters pane): narrows the mod
    /// list by status, text, category, and conflicts, and hosts the content scan.
    pub(super) fn filters_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_SMALL_GAP);
        ui.strong("Game Setup");
        let install = discover_install_at(&self.game_root());
        match &install
        {
            Some(install) if !install.adapter.has_sa_runtime_mechanics() => {
                game_descriptor_summary(ui, install);
            }
            _ => game_setup_summary(ui, &self.state.infrastructure),
        }
        ui.separator();
        ui.strong("Filters");
        ui.separator();

        ui.label("Status");
        ui.selectable_value(&mut self.filters.mod_status, ModStatusFilter::All, "All");
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Enabled,
            "Enabled",
        );
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Disabled,
            "Disabled",
        );
        ui.separator();

        ui.label("Search");
        ui.add(
            egui::TextEdit::singleline(&mut self.filters.mod_text)
                .hint_text("name, author, summary or id")
                .desired_width(f32::INFINITY),
        );
        if ui
            .small_button("Refresh names & thumbnails")
            .on_hover_text(
                "Re-read each package's metadata/readme and cache a thumbnail; confirmed \
                 Nexus/GitHub sources are refreshed too",
            )
            .clicked()
        {
            self.refresh_all_display_metadata(ui.ctx());
        }
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Category");
            if ui.small_button("clear").clicked()
            {
                self.filters.mod_category = None;
            }
        });
        if ui
            .selectable_label(self.filters.mod_category.is_none(), "All categories")
            .clicked()
        {
            self.filters.mod_category = None;
        }
        for category in ContentCategory::all()
        {
            let selected = self.filters.mod_category == Some(category);
            if ui.selectable_label(selected, category.label()).clicked()
            {
                self.filters.mod_category = Some(category);
            }
        }
        ui.separator();

        // User-assigned categories (from mod annotations), if any exist.
        let user_categories: std::collections::BTreeSet<String> = self
            .mod_meta
            .values()
            .flat_map(|meta| meta.categories.iter().cloned())
            .collect();
        if !user_categories.is_empty()
        {
            ui.horizontal(|ui| {
                ui.label("My categories");
                if ui.small_button("clear").clicked()
                {
                    self.filters.mod_user_category = None;
                }
            });
            if ui
                .selectable_label(self.filters.mod_user_category.is_none(), "Any")
                .clicked()
            {
                self.filters.mod_user_category = None;
            }
            for category in &user_categories
            {
                let selected = self.filters.mod_user_category.as_deref() == Some(category.as_str());
                if ui.selectable_label(selected, category).clicked()
                {
                    self.filters.mod_user_category = Some(category.clone());
                }
            }
            ui.separator();
        }

        let scanned = self.content.index.is_some();
        ui.add_enabled_ui(scanned, |ui| {
            ui.checkbox(&mut self.filters.mod_conflicts, "Conflicts only")
                .on_hover_text("Mods that overwrite or are overwritten (needs a content scan)");
        });
        if ui
            .button("Analyze content")
            .on_hover_text("Scan enabled mods for content flags and conflicts")
            .clicked()
        {
            self.rescan_content();
        }
        ui.horizontal(|ui| {
            if ui
                .button("Check updates")
                .on_hover_text("Query each mod's confirmed update source and refresh the badges")
                .clicked()
            {
                self.check_updates_now(ui.ctx());
            }
            let updates_ready = self
                .content
                .updates
                .as_ref()
                .map(|badges| !badges.is_empty())
                .unwrap_or(false);
            if ui
                .add_enabled(
                    updates_ready && !self.is_busy(),
                    egui::Button::new("Update all"),
                )
                .on_hover_text("Review a plan for every available update, then apply it")
                .on_disabled_hover_text(
                    "Run Check updates first; a background task is running",
                )
                .clicked()
            {
                self.plan_update_all();
            }
        });
        match &self.content.index
        {
            Some(index) => {
                let conflicts = index.conflict_count();
                if conflicts == 0
                {
                    ui.weak("no conflicts");
                }
                else
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
            }
            None => {
                ui.weak("not analyzed");
            }
        }
        if !scanned && (self.filters.mod_category.is_some() || self.filters.mod_conflicts)
        {
            ui.weak("category/conflict filters need Analyze");
        }

        ui.separator();
        ui.strong("Diagnostics");
        self.diagnostics_summary(ui);
    }

    /// ModLoader last-run log health and CLEO health, from the last content scan.
    /// Each issue line is clickable and jumps to its viewer in the Content tab.
    fn diagnostics_summary(&mut self, ui: &mut egui::Ui)
    {
        // Snapshot counts first so the borrow on `self.*` is released before a
        // click mutates `self.tab`/`self.content.category`.
        let modloader = self
            .modloader_log
            .as_ref()
            .map(|log| (log.is_clean(), log.errors.len(), log.warnings.len()));
        let cleo = self.cleo_diagnostics.as_ref().map(|diag| {
            (
                diag.is_empty(),
                diag.blacklisted_plugins.len()
                    + diag.fxt_conflicts.len()
                    + diag.script_issues.len(),
            )
        });
        let warn = ui.visuals().warn_fg_color;

        let modloader_jump = match modloader {
            None => {
                ui.weak("ModLoader: run Analyze");
                false
            }
            Some((true, _, _)) => {
                ui.weak("ModLoader: clean last run");
                false
            }
            Some((false, errors, warnings)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("ModLoader: {errors} err · {warnings} warn"))
                        .color(warn),
                )
                .on_hover_text("Open the ModLoader viewer")
                .clicked(),
        };
        if modloader_jump
        {
            self.content.category = Some(ContentCategory::ModLoader);
            self.tab = UiTab::Content;
        }

        let cleo_jump = match cleo {
            None => {
                ui.weak("CLEO: run Analyze");
                false
            }
            Some((true, _)) => {
                ui.weak("CLEO: healthy");
                false
            }
            Some((false, count)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!(
                        "CLEO: {count} issue{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .color(warn),
                )
                .on_hover_text("Open the CLEO viewer")
                .clicked(),
        };
        if cleo_jump
        {
            self.content.category = Some(ContentCategory::Cleo);
            self.tab = UiTab::Content;
        }

        // Overwrite (unmanaged game-folder files) — only meaningful after a scan.
        if self.content.index.is_some()
        {
            let unmanaged = self.overwrite_files.len();
            if unmanaged == 0
            {
                ui.weak("Unmanaged: none");
            } else if ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("Unmanaged: {unmanaged} files")).color(warn),
                )
                .on_hover_text("Game-folder files no enabled mod owns — see the Play tab")
                .clicked()
            {
                self.tab = UiTab::Run;
            }
        }
    }

    /// The centre pane — the always-visible mod list (load order) with its profile
    /// settings and per-profile root overrides. This is the heart of the window.
    pub(super) fn mods_center_panel(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let enabled = entries.iter().filter(|entry| entry.enabled).count();
        ui.add_space(UI_SMALL_GAP);
        ui.horizontal(|ui| {
            ui.heading(format!("Mods — {}", self.profile_label(&self.selected_profile)));
            ui.label(format!("{enabled}/{} enabled", entries.len()));
        });
        egui::CollapsingHeader::new("Profile settings")
            .id_salt("profile_settings")
            .show(ui, |ui| {
                self.profile_management_panel(ui);
                self.profile_launch_args_panel(ui);
            });
        ui.separator();
        if entries.is_empty()
        {
            ui.label("No mods in this profile.");
            ui.horizontal(|ui| {
                if ui.button("Import a mod").clicked()
                {
                    self.tab = UiTab::Import;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .button("ï¼‹ Separator")
                .on_hover_text("Add a labeled group divider at the top; move it with ▲/▼")
                .clicked()
            {
                self.add_separator(0);
            }
            if ui
                .button("Solve load order")
                .on_hover_text(
                    "Apply ordering rules (catalog priority_above and each mod's priority_above) and write the result to this profile",
                )
                .clicked()
            {
                self.solve_load_order();
            }
        });
        self.conflict_pair_panel(ui);
        let visible = self.compute_visible_mods(&entries);
        self.profile_mod_order_list(ui, &entries, visible.as_ref());
        self.profile_root_overrides_panel(ui, &entries);
    }

    /// Winner/loser conflict pairs for the profile, with a button per pair that
    /// moves the losing mod after the winning one. Loaded on request (one
    /// content scan), never recomputed per frame.
    fn conflict_pair_panel(&mut self, ui: &mut egui::Ui)
    {
        let mut load = false;
        let mut prefer: Option<(String, String)> = None;
        let mut choose: Option<(String, String)> = None;
        let mut clear_choice: Option<String> = None;
        egui::CollapsingHeader::new("Conflict pairs (load order)")
            .id_salt("conflict_pair_panel")
            .default_open(false)
            .show(ui, |ui| {
                load = ui
                    .button("Show pairs")
                    .on_hover_text(
                        "Winner/loser pairs across shared files; moving the loser after the winner flips which copy lands (`conflicts --diff` shows what actually differs)",
                    )
                    .clicked();
                let Some(report) = self.conflict_report.as_ref() else {
                    return;
                };
                if report.steps.shared > 0
                {
                    ui.weak(format!(
                        "{} shared external-tool target(s): {} decided, {} undecided (steps are decided in the Steps tab)",
                        report.steps.shared, report.steps.decided, report.steps.undecided
                    ));
                }
                if !report.cross_kind.is_empty()
                {
                    ui.weak(format!(
                        "{} file(s) are copied and also written by an external-tool step (the step overwrites the copy; apply one)",
                        report.cross_kind.len()
                    ));
                    for collision in report.cross_kind.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (copied: {}; step: {}){chosen}",
                            collision.target,
                            collision.copies.join(", "),
                            collision.steps.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers(),
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                if !report.bootstrap.is_empty()
                {
                    ui.weak(format!(
                        "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider)",
                        report.bootstrap.len()
                    ));
                    for collision in report.bootstrap.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (providers: {}){chosen}",
                            collision.target,
                            collision.providers.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers,
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                let pairs = &report.pairs;
                if pairs.is_empty()
                {
                    ui.weak("No conflicting file pairs in this profile.");
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for pair in pairs.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                        {
                            ui.horizontal(|ui| {
                                let clicked = ui
                                    .small_button(format!("Prefer {}", pair.loser))
                                    .on_hover_text(
                                        "Move the losing mod after the winning one so its copies win the pair's shared files",
                                    )
                                    .clicked();
                                if clicked
                                {
                                    prefer = Some((pair.winner.clone(), pair.loser.clone()));
                                }
                                ui.monospace(format!(
                                    "{} lands over {} for {} shared file(s)",
                                    pair.winner, pair.loser, pair.files
                                ));
                            });
                        }
                        if pairs.len() > CONFLICT_PAIR_ROWS_SHOWN
                        {
                            ui.weak(format!(
                                "{} more pair(s); `conflicts --by-mod` lists all",
                                pairs.len() - CONFLICT_PAIR_ROWS_SHOWN
                            ));
                        }
                    });
            });
        if load
        {
            self.load_conflict_pairs();
        }
        if let Some((winner, loser)) = prefer
        {
            self.prefer_conflict_pair(&winner, &loser);
        }
        if let Some((target, provider)) = choose
        {
            self.set_runtime_choice(&target, &provider);
        }
        if let Some(target) = clear_choice
        {
            self.clear_runtime_choice(&target);
        }
    }

    /// One "Use N" button per provider for a file load order cannot decide;
    /// hovering names the full mod id. Returns the clicked choice.
    fn provider_choice_row(
        ui: &mut egui::Ui,
        target: &str,
        providers: &[String],
        choice: &mut Option<(String, String)>,
    )
    {
        ui.horizontal(|ui| {
            for (index, provider) in providers.iter().enumerate()
            {
                let clicked = ui
                    .small_button(format!("Use {}", index + 1))
                    .on_hover_text(provider)
                    .clicked();
                if clicked
                {
                    *choice = Some((target.to_string(), provider.clone()));
                }
            }
        });
    }

    /// The "clear" control for a row that already has a recorded decision.
    fn clear_choice_button(
        ui: &mut egui::Ui,
        target: &str,
        decision: ChoiceDecision,
        clear: &mut Option<String>,
    )
    {
        if !decision.is_recorded()
        {
            return;
        }
        let clicked = ui.small_button("clear").clicked();
        if clicked
        {
            *clear = Some(target.to_string());
        }
    }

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
            && self
                .environment
                .as_ref()
                .map(|(profile, _)| profile != &self.selected_profile)
                .unwrap_or(true)
        {
            self.refresh_environment();
        }
        ui.add_space(UI_TINY_GAP);
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        // ModLoader is San Andreas-only; a persisted tab on another install
        // would render SA diagnostics against a GTA IV/Saints Row folder.
        let sa_runtime = adapter
            .map(|adapter| adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if self.tab == UiTab::ModLoader && !sa_runtime
        {
            self.tab = UiTab::Game;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, UiTab::Content, "Content");
            if sa_runtime
            {
                ui.selectable_value(&mut self.tab, UiTab::ModLoader, "ModLoader");
            }
            ui.selectable_value(&mut self.tab, UiTab::Import, "Import");
            ui.selectable_value(&mut self.tab, UiTab::Run, "Play");
            ui.selectable_value(&mut self.tab, UiTab::Mods, "Library");
            ui.selectable_value(&mut self.tab, UiTab::Telemetry, "Telemetry");
            ui.selectable_value(&mut self.tab, UiTab::Health, "Health");
            ui.selectable_value(&mut self.tab, UiTab::Saves, "Saves");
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
                        UiTab::ModLoader => self.modloader_panel(ui),
                        UiTab::Import => self.import_panel(ui),
                        UiTab::Run => self.run_panel(ui),
                        UiTab::Telemetry => self.telemetry_panel(ui),
                        UiTab::Health => self.health_panel(ui),
                        UiTab::Saves => self.saves_panel(ui),
                        UiTab::Game => self.game_panel(ui),
                        // Overview, plus the retired Profiles tab, land here.
                        _ => self.home_panel(ui),
                    });
            }
        }
    }
}

impl SanAndreasModUi
{
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui)
    {
        let busy_label = self.task_label().map(str::to_string);
        ui.horizontal(|ui| {
            if let Some(label) = busy_label
            {
                ui.add(egui::Spinner::new());
                ui.strong(format!("{label}…"));
                if let Some(slot) = &self.update.progress
                    && let Ok(guard) = slot.lock()
                    && let Some(progress) = guard.as_ref()
                {
                    ui.label(&progress.stage);
                    if let Some(total) = progress.total.filter(|total| *total > 0)
                    {
                        ui.add(
                            egui::ProgressBar::new(
                                (progress.received as f32 / total as f32).clamp(0.0, 1.0),
                            )
                            .desired_width(PROGRESS_BAR_WIDTH)
                            .show_percentage(),
                        );
                    }
                    if progress.total_items > 0
                    {
                        ui.weak(format!(
                            "{}/{}",
                            progress.completed, progress.total_items
                        ));
                    }
                }
                ui.separator();
            }
            ui.strong(readiness_label(self));
            ui.separator();

            // At-a-glance state chips, so the status bar is more than a log line.
            let enabled = selected_profile_entries(&self.state, &self.selected_profile)
                .iter()
                .filter(|entry| entry.enabled)
                .count();
            ui.label(format!("{enabled} enabled"));

            if self.game_child.is_some()
            {
                ui.separator();
                let running_color = egui::Color32::from_rgb(
                    RUNNING_STATUS_RED,
                    RUNNING_STATUS_GREEN,
                    RUNNING_STATUS_BLUE,
                );
                ui.colored_label(running_color, "? running");
            }
            if let Some(index) = &self.content.index
            {
                ui.separator();
                let conflicts = index.conflict_count();
                if conflicts > 0
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
                else
                {
                    ui.weak("0 conflicts");
                }
            }
            let pending = self.pending_runs.len();
            if pending > 0
            {
                ui.separator();
                let warn = ui.visuals().warn_fg_color;
                ui.colored_label(warn, format!("⚠ {pending} to clean"));
            }
            // Post-scan reality checks: what ModLoader logged last run and CLEO
            // health. Only shown when there is something to flag.
            if let Some(log) = &self.modloader_log
            {
                if !log.is_clean()
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("ML {} err", log.errors.len()))
                        .on_hover_text(
                            "ModLoader reported errors last run — see the ModLoader viewer",
                        );
                }
            }
            if let Some(diag) = &self.cleo_diagnostics
            {
                let issues = diag.blacklisted_plugins.len()
                    + diag.fxt_conflicts.len()
                    + diag.script_issues.len();
                if issues > 0
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("CLEO {issues}"))
                        .on_hover_text("CLEO health issues — see the CLEO viewer");
                }
            }

            ui.separator();
            // Status message last, truncated so a long line can't push the chips
            // off-screen.
            ui.add(egui::Label::new(&self.status).truncate());
        });
    }

    /// A dismissible banner for the most recent error, so it persists instead of
    /// being overwritten by the next transient status line.
    pub(super) fn error_banner(&mut self, ctx: &egui::Context)
    {
        let Some(message) = self.last_error.to_owned() else {
            return;
        };
        let color =
            egui::Color32::from_rgb(ERROR_BANNER_RED, ERROR_BANNER_GREEN, ERROR_BANNER_BLUE);
        egui::TopBottomPanel::top("error_banner").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Dismiss").clicked()
                {
                    self.last_error = None;
                }
                ui.colored_label(color, "⚠");
                ui.colored_label(color, message);
            });
        });
    }

    /// Modal confirmation for destructive actions. Runs the queued action on
    /// confirm, discards it on cancel.
    pub(super) fn confirm_modal(&mut self, ctx: &egui::Context)
    {
        let Some(confirm) = self.pending_confirm.as_ref() else {
            return;
        };
        let title = confirm.title.clone();
        let message = confirm.message.clone();
        let confirm_label = confirm.confirm_label.clone();

        let mut confirmed = None;
        // A real modal dims and blocks the background, so destructive-action
        // buttons behind it cannot be clicked while the prompt is open.
        let modal = egui::Modal::new(egui::Id::new("confirm_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(message);
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button(confirm_label).clicked()
                {
                    confirmed = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    confirmed = Some(false);
                }
            });
        });
        // Clicking the dimmed backdrop or pressing Escape cancels the action.
        if modal.should_close()
        {
            confirmed = Some(false);
        }

        match confirmed
        {
            Some(true) => {
                if let Some(confirm) = self.pending_confirm.take()
                {
                    self.run_confirmed_action(confirm.action);
                }
            }
            Some(false) => self.pending_confirm = None,
            None => {}
        }
    }

    /// Confirmation for a managed environment launch when the live saves changed
    /// outside the manager. Accepting preserves them as an external revision.
    pub(super) fn managed_launch_modal(&mut self, ctx: &egui::Context)
    {
        let Some(request) = self.launch.pending_managed.as_ref() else {
            return;
        };
        let changes = request.external_changes.clone();
        let save_set = request.save_set.clone();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("managed_launch_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("Live saves changed outside the manager");
            ui.label(format!(
                "Save set `{save_set}` last left a different live save state. Continuing \
                 preserves the current live saves as an external revision, then materializes \
                 the set and restores the live state after the game exits."
            ));
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &changes
                    {
                        ui.monospace(line);
                    }
                });
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Preserve and launch").clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                if let Some(mut request) = self.launch.pending_managed.take()
                {
                    request.accept_external = true;
                    self.start_managed_launch(ctx, request);
                }
            }
            Some(false) => self.launch.pending_managed = None,
            None => {}
        }
    }

    /// First-use choice for a profile without a save set: inherit the live
    /// saves once or start an empty vault.
    pub(super) fn vault_choice_modal(&mut self, ctx: &egui::Context)
    {
        let Some(choice) = self.pending_vault_choice.as_ref() else {
            return;
        };
        let save_set = choice.save_set.clone();
        let profile = choice.profile.clone();
        let mut decision: Option<bool> = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("vault_choice_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("First managed launch");
            ui.label(format!(
                "Profile `{profile}` has no save set. Create `{save_set}` as its default \
                 vault now?"
            ));
            ui.label(
                "Inheriting the live saves keeps your current progress. Starting empty begins \
                 a new progression; an existing snapshot can still be selected by binding \
                 another set in Health → Save sets and sessions.",
            );
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Inherit live saves").clicked()
                {
                    decision = Some(true);
                }
                if ui.button("Start empty").clicked()
                {
                    decision = Some(false);
                }
                if ui.button("Cancel").clicked()
                {
                    cancel = true;
                }
            });
        });
        if modal.should_close()
        {
            cancel = true;
        }
        if cancel
        {
            self.pending_vault_choice = None;
        }
        else if let Some(inherit) = decision
        {
            self.resolve_vault_choice(
                ctx,
                if inherit
                {
                    crate::ui::actions::VaultStart::InheritLive
                }
                else
                {
                    crate::ui::actions::VaultStart::Empty
                },
            );
        }
    }

    /// Review modal for updates: every planned mod can be included or left out
    /// before any download or import happens. The chosen flags are written back
    /// to the plan file because applying re-reads it.
    pub(super) fn update_plan_modal(&mut self, ctx: &egui::Context)
    {
        let Some(mut plan) = self.update.plan.take() else {
            return;
        };
        let skipped = plan.skipped.clone();
        let title = if self.update.plan_title.trim().is_empty()
        {
            "Update".to_string()
        }
        else
        {
            self.update.plan_title.clone()
        };
        let count = plan.items.iter().filter(|item| item.include).count();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("update_plan_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(format!(
                "{count} update(s) selected. Each is downloaded and re-imported under its \
                 existing id; the current version and the profile are captured first, so \
                 the batch can be rolled back."
            ));
            ui.add_space(DETAIL_ROW_GAP);
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for item in plan.items.iter_mut()
                    {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut item.include, "");
                            ui.monospace(item.mod_id.as_str());
                            match &item.from_version
                            {
                                Some(from) => {
                                    ui.label(format!("{from} → {}", item.to_version));
                                }
                                None => {
                                    ui.label(format!("→ {}", item.to_version));
                                }
                            }
                            if item.is_dependency
                            {
                                ui.weak("dependency");
                            }
                            if let Some(size) = item.download.size
                            {
                                ui.weak(human_bytes(size));
                            }
                            if let Some(compatibility) = &item.compatibility
                            {
                                ui.weak(compatibility.as_str());
                            }
                            ui.weak(format!("[{}]", item.source_kind));
                            if let Some(url) = item.page_url.clone()
                            {
                                if ui
                                    .small_button("page")
                                    .on_hover_text(url.as_str())
                                    .clicked()
                                {
                                    ui.ctx()
                                        .open_url(egui::OpenUrl::new_tab(url));
                                }
                            }
                        });
                    }
                });
            if !skipped.is_empty()
            {
                egui::CollapsingHeader::new(format!("Skipped ({})", skipped.len()))
                    .id_salt("update_plan_skipped")
                    .default_open(false)
                    .show(ui, |ui| {
                        for line in &skipped
                        {
                            ui.weak(line);
                        }
                    });
            }
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                let any = plan.items.iter().any(|item| item.include);
                if ui
                    .add_enabled(any, egui::Button::new("Apply updates"))
                    .clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                match write_update_plan(&self.game_root(), &plan)
                {
                    Ok(_) =>
                    {
                        self.update.plan = Some(plan);
                        self.apply_pending_update_plan(ctx);
                    }
                    Err(err) =>
                    {
                        self.update.plan = Some(plan);
                        self.record_error(err);
                    }
                }
            }
            Some(false) => {}
            None =>
            {
                self.update.plan = Some(plan);
            }
        }
    }
}
