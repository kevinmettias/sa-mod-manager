//! The Health dashboard: the doctor action bar and every Health section in display order.
// file-size: allow: health_panel is one 479-line function that draws the action bar and every Health section in order within one egui frame, so its body cannot be divided by moving items

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::{WIDE_FIELD_WIDTH, collect_local_packages, human_bytes, human_datetime, HEALTH_LIST_LIMIT};

/// Fixed field widths and list bounds for the Health page.
pub(in crate::views) const MAX_KEPT_VERSIONS: usize = 50;

/// Trash batches listed in the Health tab before the list is truncated.
pub(in crate::views) const TRASH_VISIBLE_BATCHES: usize = 20;

impl ManagerWindow
{

    /// The Health tab: the same findings as `doctor`, with explicit refresh so no
    /// disk work happens on every frame.
    pub(crate) fn health_panel(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        let loader_folder_example = categories
            .loader_folders()
            .folder()
            .map_or_else(|| return loader_label.to_lowercase(), str::to_string);
        let loader_rules = crate::planning::LoaderRules::of_game(&self.game_root());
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
            if let Some(profiles) = loader_rules.profiles()
                && ui
                    .button(format!("Prune {loader_label} profiles"))
                    .on_hover_text(format!("Journaled removal of stale {} sections", profiles.managed_sections()))
                    .clicked()
            {
                self.request_prune_folder_loader();
            }
            if ui
                .button("Apply safe fixes")
                .on_hover_text(format!(
                    "Like `doctor --fix`: prune stale {loader_label} profiles and apply catalog fixes \
                     (IgnoreFiles + priorities) to the active profile. Journaled; never deletes \
                     mod files."
                ))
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
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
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
            if let Some(summary) = self.summaries.baseline.clone()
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
            if ui
                .button("Export experiment record")
                .on_hover_text(
                    "Write a portable record of this profile's identity, environment recipe, \
                     bound save revision and mod source hashes, with a digest",
                )
                .clicked()
            {
                self.export_experiment_record();
            }
            if ui
                .button("Verify experiment record")
                .on_hover_text(
                    "Compare a saved record with the environment currently on disk",
                )
                .clicked()
            {
                self.verify_experiment_record_from_ui();
            }
            if ui
                .button("Inspect save file…")
                .on_hover_text(
                    "What the game's plugin says about a save: checksum, name and its own facts. Nothing is changed",
                )
                .clicked()
            {
                self.inspect_save_file_from_ui();
            }
            if ui
                .button("Inspect archive…")
                .on_hover_text(
                    "Read-only: what an archive of a game holds, and whether it is sound",
                )
                .clicked()
            {
                self.inspect_archive_from_ui();
            }
        });
        self.health_save_sets_panel(ui);
        ui.collapsing("Completion gate", |ui| {
            if ui
                .button("Measure gate")
                .on_hover_text(
                    "Measure the review's completion rungs for the selected profile \
                     (same as `report gate`)",
                )
                .clicked()
            {
                self.refresh_completion_gate();
            }
            let report = self.completion_gate.clone();
            let Some(report) = report
            else
            {
                ui.weak("Not measured for this profile yet.");
                return;
            };
            ui.weak(format!(
                "{} ok, {} attention, {} blocked, {} manual, {} unknown",
                report.summary.ok,
                report.summary.attention,
                report.summary.blocked,
                report.summary.manual,
                report.summary.unknown
            ));
            if report.profile != self.selected_profile
            {
                ui.weak(format!(
                    "Measured for {}; measure again for the selected profile.",
                    report.profile
                ));
                return;
            }
            for item in &report.items
            {
                let warn = matches!(item.status.label(), "attention" | "blocked");
                let text = format!("[{}] {}: {}", item.status.label(), item.id, item.detail);
                if warn
                {
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                }
                else
                {
                    ui.label(text);
                }
            }
        });
        ui.collapsing("Development links", |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.inputs.dev_link_target)
                        .hint_text(format!("target, e.g. {loader_folder_example}/MyMod"))
                        .desired_width(WIDE_FIELD_WIDTH),
                );
                if ui
                    .button("Link folder…")
                    .on_hover_text(
                        "Register a working folder as an in-place package in this profile; edits \
                         are copied on the next run",
                    )
                    .clicked()
                {
                    self.link_dev_folder_from_ui();
                }
            });
            let profile = self.selected_profile.clone();
            let packages =
                collect_local_packages(&self.game_root(), &profile).unwrap_or_default();
            if packages.is_empty()
            {
                ui.weak("No in-place/dev packages for this profile.");
            }
            for package in &packages
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} [{}] {} → {}",
                        package.id,
                        package.kind,
                        package.source,
                        package.target.as_deref().unwrap_or("(live folder)")
                    ));
                    if ui
                        .small_button("Refresh baseline")
                        .on_hover_text(
                            "Re-record this folder's counts/fingerprints after a deploy",
                        )
                        .clicked()
                    {
                        self.refresh_dev_package_now(&package.id);
                    }
                    if ui
                        .small_button("Unlink")
                        .on_hover_text(
                            "Remove from every profile; package/config go to trash, source is kept",
                        )
                        .clicked()
                    {
                        self.request_unlink_dev_package(&package.id);
                    }
                });
                if let Some(drift) = &package.drift
                {
                    let unchanged = drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty();
                    ui.weak(if unchanged
                    {
                        "files unchanged since link".to_string()
                    }
                    else
                    {
                        format!(
                            "drift: {} changed, {} added, {} removed",
                            drift.changed.len(),
                            drift.added.len(),
                            drift.removed.len()
                        )
                    });
                }
            }
        });
        self.health_update_status_panel(ui);
        ui.collapsing("Update retention", |ui| {
            ui.horizontal(|ui| {
                ui.label("Keep versions per mod");
                ui.add(egui::DragValue::new(&mut self.update.keep_versions).range(0..=MAX_KEPT_VERSIONS));
                if ui
                    .button("Check")
                    .on_hover_text("Report what would be pruned; writes nothing")
                    .clicked()
                {
                    self.prune_updates(true);
                }
                if ui
                    .button("Prune to trash")
                    .on_hover_text(
                        "Move older captured versions and update plans/batches to the manager trash",
                    )
                    .clicked()
                {
                    self.prune_updates(false);
                }
            });
            ui.weak(
                "Pruning is reversible with `trash restore`; the current version of each mod is \
                 always kept.",
            );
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
        ui.collapsing("Dependencies", |ui| {
            self.dependency_catalog_panel(ui);
        });
        ui.collapsing("Trash", |ui| {
            if !self.trash_checked
            {
                self.refresh_trash();
            }
            ui.label(format!(
                "Removed mods, old journals/backups and stale {loader_label} sections move to a \
                 restorable trash batch instead of being deleted."
            ));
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
            let hidden_batches = self.trash_batches.len().saturating_sub(TRASH_VISIBLE_BATCHES);
            if hidden_batches > 0
            {
                ui.weak(format!("{hidden_batches} more batch(es) not shown"));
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
        ui.collapsing("State backups", |ui| {
            if !self.state_backups_checked
            {
                self.refresh_state_backups();
            }
            ui.label(
                "Verified snapshots of profiles, mod configs, settings and metadata. Game files \
                 and the mod library keep their own journals, trash, environment and version \
                 backups.",
            );
            ui.weak(format!(
                "Automatic snapshots: {}; keep {} (config: state_backup_mode/state_backup_keep)",
                crate::settings::state_backup_mode(),
                crate::settings::state_backup_keep()
            ));
            ui.horizontal(|ui| {
                if ui.button("Create now").clicked()
                {
                    self.create_state_backup_now();
                }
                if ui.button("Refresh").clicked()
                {
                    self.refresh_state_backups();
                }
                if ui.button("Verify").clicked()
                {
                    self.verify_state_backup_selected();
                }
                if ui.button("Prune").clicked()
                {
                    self.prune_state_backups_now();
                }
            });
            if self.state_backups.is_empty()
            {
                ui.weak("No state backups yet.");
                return;
            }
            let mut restore: Option<String> = None;
            for backup in self.state_backups.iter().take(HEALTH_LIST_LIMIT)
            {
                ui.horizontal(|ui| {
                    let selected = self.state_backup_selected == backup.id;
                    if ui.selectable_label(selected, &backup.id).clicked()
                    {
                        self.state_backup_selected = backup.id.clone();
                    }
                    ui.weak(format!(
                        "{} file(s), {} — {}{}",
                        backup.files,
                        human_bytes(backup.bytes),
                        backup.reason,
                        if backup.in_progress { " [incomplete]" } else { "" }
                    ));
                    if ui.small_button("restore").clicked()
                    {
                        restore = Some(backup.id.clone());
                    }
                });
                if let Some(error) = &backup.error
                {
                    ui.weak(format!("error: {error}"));
                }
            }
            if let Some(id) = restore
            {
                self.request_restore_state_backup(&id);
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
            ui.label(format!("Activated {loader_label} profile: {activated}"));
        }
        ui.separator();
        let mut shown = 0usize;
        for finding in &report.findings
        {
            if finding.suppressed && !self.doctor_show_suppressed
            {
                continue;
            }
            shown = shown.saturating_add(1);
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
