
/// Trash batches listed in the Health tab before the list is truncated.
const TRASH_VISIBLE_BATCHES: usize = 20;

impl SanAndreasModUi
{
    /// The Health tab: the same findings as `doctor`, with explicit refresh so no
    /// disk work happens on every frame.
    pub(super) fn health_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.heading("Health");
            if ui.button("Refresh").clicked()
            {
                self.refresh_doctor();
            }
            ui.checkbox(&mut self.doctor_show_suppressed, "Show suppressed");
        });
        ui.horizontal(|ui| {
            if ui.button("Verify bootstrap").clicked()
            {
                self.refresh_bootstrap();
            }
            if ui
                .button("Collect old runs")
                .on_hover_text("Prune old journals/backups into restorable trash")
                .clicked()
            {
                self.collect_old_runs();
            }
            if ui
                .button("Prune ModLoader profiles")
                .on_hover_text("Journaled removal of stale [Profiles.SAMM_*] sections")
                .clicked()
            {
                self.request_prune_modloader();
            }
            if ui
                .button("Apply safe fixes")
                .on_hover_text(
                    "Like `doctor --fix`: prune stale ModLoader profiles and apply catalog fixes \
                     (IgnoreFiles + priorities) to the active profile. Journaled; never deletes \
                     mod files.",
                )
                .clicked()
            {
                self.apply_doctor_fixes();
            }
            let interrupted_install = self
                .doctor
                .as_ref()
                .map(|report| {
                    report
                        .findings
                        .iter()
                        .any(|finding| finding.id == "install.interrupted")
                })
                .unwrap_or(false);
            if interrupted_install
                && ui
                    .button("Recover interrupted install")
                    .on_hover_text(
                        "Roll back the crashed install from its journal and clear the install lock",
                    )
                    .clicked()
            {
                self.request_recover_install();
            }
            if ui.button("Create baseline").clicked()
            {
                self.create_baseline_now();
            }
            if ui.button("Check baseline").clicked()
            {
                self.check_baseline_now();
            }
            if let Some(summary) = self.baseline_summary.clone()
            {
                ui.monospace(summary);
            }
            if let Some(report) = &self.bootstrap_report
            {
                ui.label(format!(
                    "bootstrap: {} required error(s), {} optional warning(s)",
                    report.errors, report.warnings
                ));
            }
        });
        if let Some(report) = &self.bootstrap_report
        {
            ui.collapsing("Bootstrap components", |ui| {
                for check in &report.checks
                {
                    let status = if check.ok {
                        "ok"
                    } else if check.required {
                        "MISSING"
                    } else {
                        "warn"
                    };
                    ui.monospace(format!("[{status}] {}: {}", check.label, check.detail));
                }
            });
        }
        // Body runs only while the section is open, so the catalog check is not
        // repeated every frame.
        ui.collapsing("Dependencies (SA catalog)", |ui| {
            let is_sa = discover_install_at(&self.game_root())
                .map(|install| install.adapter.has_sa_runtime_mechanics())
                .unwrap_or(false);
            if !is_sa
            {
                ui.weak("The dependency catalog covers GTA SA only.");
                return;
            }
            for status in collect_dependency_status(&self.game_root())
            {
                let state = if status.found { "present" } else { "missing" };
                let label = format!(
                    "[{state}] {}{}",
                    status.name,
                    if status.optional { " (optional)" } else { "" }
                );
                ui.monospace(label);
                if !status.found
                {
                    if status.has_source
                    {
                        let confirming = self.pending_fetch.as_deref() == Some(status.id.as_str());
                        let label = if confirming { "Confirm fetch" } else { "Fetch" };
                        if ui.button(label).on_hover_text(
                            "Downloads only after a second click; HTTPS and SHA-256 verified",
                        ).clicked()
                        {
                            if confirming
                            {
                                self.pending_fetch = None;
                                let game_root = self.game_root();
                                match fetch_dependency(&game_root, &status.id, true, false, None, None)
                                {
                                    Ok(path) => {
                                        self.last_error = None;
                                        self.status = format!("fetched {}", path.display());
                                    }
                                    Err(err) => self.record_error(err),
                                }
                            }
                            else
                            {
                                self.pending_fetch = Some(status.id.clone());
                                self.status = format!(
                                    "click Confirm fetch to download {}",
                                    status.name
                                );
                            }
                        }
                    }
                    else
                    {
                        ui.weak("no fetch source configured in the dependency catalog");
                    }
                }
            }
        });
        ui.collapsing("Trash", |ui| {
            if !self.trash_checked
            {
                self.refresh_trash();
            }
            ui.label(
                "Removed mods, old journals/backups and stale ModLoader sections move to a \
                 restorable trash batch instead of being deleted.",
            );
            ui.horizontal(|ui| {
                if ui.button("Refresh").clicked()
                {
                    self.refresh_trash();
                }
                ui.checkbox(&mut self.force_trash_restore, "Replace files that exist now")
                    .on_hover_text(
                        "Without this, a restore refuses before moving anything when an original \
                         path already exists.",
                    );
            });
            if self.trash_batches.is_empty()
            {
                ui.weak("Trash is empty.");
                return;
            }
            let mut restore: Option<String> = None;
            for batch in self.trash_batches.iter().take(TRASH_VISIBLE_BATCHES)
            {
                ui.horizontal(|ui| {
                    ui.monospace(&batch.name);
                    ui.weak(format!(
                        "{} item(s), {} — {}",
                        batch.entries.len(),
                        human_bytes(batch.bytes),
                        human_datetime(batch.created_unix)
                    ));
                    if ui.small_button("restore").clicked()
                    {
                        restore = Some(batch.name.clone());
                    }
                });
            }
            if self.trash_batches.len() > TRASH_VISIBLE_BATCHES
            {
                ui.weak(format!(
                    "{} more batch(es) not shown",
                    self.trash_batches.len() - TRASH_VISIBLE_BATCHES
                ));
            }
            if let Some(name) = restore
            {
                self.request_restore_trash(&name);
            }
            if ui
                .button("Empty all trash")
                .on_hover_text("Permanently delete every trash batch; cannot be undone")
                .clicked()
            {
                self.request_empty_trash();
            }
        });
        let Some(report) = &self.doctor else {
            ui.label("No doctor report yet.");
            return;
        };
        ui.label(format!(
            "{} error(s), {} warning(s), {} info(s)",
            report.summary.errors, report.summary.warnings, report.summary.infos
        ));
        ui.label(format!("Profile: {}", report.profile));
        if let Some(activated) = &report.activated_profile
        {
            ui.label(format!("Activated ModLoader profile: {activated}"));
        }
        ui.separator();
        let mut shown = 0usize;
        for finding in &report.findings
        {
            if finding.suppressed && !self.doctor_show_suppressed
            {
                continue;
            }
            shown += 1;
            let title = format!("[{}] {}", finding.severity.label(), finding.title);
            ui.collapsing(title, |ui| {
                ui.label(&finding.detail);
                for evidence in &finding.evidence
                {
                    ui.label(evidence);
                }
                if let Some(fix) = &finding.suggested_fix
                {
                    ui.colored_label(ui.visuals().warn_fg_color, fix);
                }
            });
        }
        if shown == 0
        {
            ui.label("No findings.");
        }
        ui.separator();
        if let Some(journal) = &report.latest_journal
        {
            ui.label(format!("Latest journal: {journal}"));
        }
        if let Some(last_run) = &report.last_run
        {
            ui.label(format!(
                "Last run: {} ({}, exit {:?}, {} ms)",
                last_run.txid,
                last_run.result,
                last_run.exit_code,
                last_run.duration_ms.unwrap_or(0)
            ));
        }
    }
}
