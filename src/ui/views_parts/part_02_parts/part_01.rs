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
include!("part_02_impl_01.rs");
include!("part_02_impl_02.rs");
include!("part_02_impl_03.rs");
include!("part_02_impl_04.rs");
include!("part_02_impl_05.rs");
include!("part_02_impl_06.rs");
include!("part_02_impl_07.rs");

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
                        let fraction = (progress.received as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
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
