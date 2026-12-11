/// Fixed field widths and list bounds for the Health page.
const MAX_KEPT_VERSIONS: usize = 50;
const HEALTH_LIST_LIMIT: usize = 20;
const SESSION_LIST_LIMIT: usize = 8;
/// One week, in minutes.
const MAX_UPDATE_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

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
                    "Read-only GTA SA save metadata: checksum, name, money, missions",
                )
                .clicked()
            {
                self.inspect_save_file_from_ui();
            }
            if ui
                .button("Inspect IMG archive…")
                .on_hover_text(
                    "Read-only GTA SA VER2 IMG directory: entry count, sizes, bounds",
                )
                .clicked()
            {
                self.inspect_img_from_ui();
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
                        .hint_text("target, e.g. modloader/MyMod")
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
                    let total = drift.changed.len() + drift.added.len() + drift.removed.len();
                    ui.weak(if total == 0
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
                                match fetch_dependency(&game_root, &status.id, DependencyFetch {
        confirmed: true,
        allow_unverified: false,
        url_override: None,
        sha_override: None,
    })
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

    fn health_save_sets_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Save sets and sessions", |ui| {
            let sets = self.save_panel.sets.clone();
            let sessions = self.save_panel.sessions.clone();
            let revisions = self.save_panel.detail.as_ref().map(|index| {
                (
                    index.name.clone(),
                    index.revisions.clone(),
                    index.active.clone(),
                )
            });
            let diff_report = self.save_panel.diff_report.clone();
            let bound_set = self.selected_profile_save_set();
            let selected_profile = self.selected_profile.clone();
            let mut refresh = false;
            let mut recover = false;
            let mut create = false;
            let mut capture = false;
            let mut unbind = false;
            let mut bind: Option<String> = None;
            let mut load_set: Option<String> = None;
            let mut run_diff = false;
            let mut link_artifact: Option<(String, String)> = None;
            let mut unlink_artifact: Option<(String, String, String, std::path::PathBuf)> =
                None;
            let mut import_snapshot: Option<String> = None;
            ui.horizontal(|ui| {
                if ui
                    .button("Refresh")
                    .on_hover_text("Reload save sets, revisions and session history")
                    .clicked()
                {
                    refresh = true;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.inputs.save.new_set)
                        .hint_text("new save set")
                        .desired_width(MEDIUM_FIELD_WIDTH),
                );
                if ui
                    .button("Create from live")
                    .on_hover_text("Snapshot the current live saves into a new save set")
                    .clicked()
                {
                    create = true;
                }
            });
            match &bound_set
            {
                Some(set) =>
                {
                    ui.weak(format!("{selected_profile} binds {set}"));
                    ui.horizontal(|ui| {
                        if ui
                            .button("Capture live into bound set")
                            .on_hover_text(
                                "Add the current live saves as a new revision of the bound set",
                            )
                            .clicked()
                        {
                            capture = true;
                        }
                        if ui.button("Unbind").clicked()
                        {
                            unbind = true;
                        }
                    });
                }
                None =>
                {
                    ui.weak(format!(
                        "{selected_profile} does not bind a save set"
                    ));
                }
            }
            if sets.is_empty()
            {
                ui.weak("No save sets.");
            }
            for set in &sets
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} revision(s), active {}",
                        set.name,
                        set.revisions,
                        set.active.as_deref().unwrap_or("(none)")
                    ));
                    if ui
                        .small_button("Bind")
                        .on_hover_text("Bind this set to the selected profile")
                        .clicked()
                    {
                        bind = Some(set.name.clone());
                    }
                    if ui
                        .small_button("Revisions")
                        .on_hover_text("List revisions and compare two of them")
                        .clicked()
                    {
                        load_set = Some(set.name.clone());
                    }
                });
            }
            if let Some((name, revisions, active)) = &revisions
            {
                ui.separator();
                ui.label(format!("Revisions of {name}"));
                if revisions.is_empty()
                {
                    ui.weak("No revisions.");
                }
                ui.horizontal(|ui| {
                    ui.weak("From / To");
                    ui.weak("revision");
                    ui.label("link artifact as:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_provider)
                            .hint_text("provider")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_format)
                            .hint_text("format")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    if ui
                        .button("Import snapshot…")
                        .on_hover_text(
                            "Import a directory as a new revision using the provider above \
                             (runtime, emulator, input-lab or xvpe)",
                        )
                        .clicked()
                    {
                        import_snapshot = Some(name.clone());
                    }
                });
                for revision in revisions
                {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.save_panel.diff_from, Some(revision.id.clone()), "");
                        ui.radio_value(&mut self.save_panel.diff_to, Some(revision.id.clone()), "");
                        ui.label(format!(
                            "{} {} [{}] {}{}{}{}",
                            revision.id,
                            revision.reason,
                            revision.source,
                            revision
                                .label
                                .as_deref()
                                .map(|label| format!("— {label} "))
                                .unwrap_or_default(),
                            if active.as_deref() == Some(revision.id.as_str())
                            {
                                "(active)"
                            }
                            else
                            {
                                ""
                            },
                            if revision.linked_artifacts.is_empty()
                            {
                                String::new()
                            }
                            else
                            {
                                format!(
                                    " · artifacts: {}",
                                    revision
                                        .linked_artifacts
                                        .iter()
                                        .map(|artifact| artifact.provider.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            },
                            revision
                                .save_metadata
                                .as_ref()
                                .map(|metadata| format!(
                                    " · {}{}",
                                    metadata
                                        .money
                                        .map(|money| format!("${money} "))
                                        .unwrap_or_default(),
                                    metadata
                                        .missions
                                        .map(|missions| format!("{missions} mission(s)"))
                                        .unwrap_or_default()
                                ))
                                .unwrap_or_default()
                        ));
                        if ui
                            .small_button("Link…")
                            .on_hover_text("Link an external experiment artifact to this revision")
                            .clicked()
                        {
                            link_artifact = Some((name.clone(), revision.id.clone()));
                        }
                        for artifact in &revision.linked_artifacts
                        {
                            if ui
                                .small_button(format!("× {}", artifact.provider))
                                .on_hover_text(format!(
                                    "Unlink {}\n{}",
                                    artifact.path,
                                    artifact.sha256
                                ))
                                .clicked()
                            {
                                unlink_artifact = Some((
                                    name.clone(),
                                    revision.id.clone(),
                                    artifact.provider.clone(),
                                    std::path::PathBuf::from(&artifact.path),
                                ));
                            }
                        }
                    });
                }
                if ui
                    .add_enabled(
                        self.save_panel.diff_from.is_some() && self.save_panel.diff_to.is_some(),
                        egui::Button::new("Diff selected"),
                    )
                    .on_hover_text("Compare the two selected revisions' save manifests")
                    .clicked()
                {
                    run_diff = true;
                }
                if let Some(diff) = &diff_report
                {
                    ui.weak(format!(
                        "{} → {}: +{} -{} ~{} ({} unchanged)",
                        diff.from,
                        diff.to,
                        diff.files.added,
                        diff.files.removed,
                        diff.files.changed,
                        diff.files.unchanged
                    ));
                    if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
                    {
                        ui.weak(format!(
                            "money {} → {}, missions {} → {}",
                            before
                                .money
                                .map(|money| format!("${money}"))
                                .unwrap_or_else(|| "?".to_string()),
                            after
                                .money
                                .map(|money| format!("${money}"))
                                .unwrap_or_else(|| "?".to_string()),
                            before
                                .missions
                                .map(|missions| missions.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                            after
                                .missions
                                .map(|missions| missions.to_string())
                                .unwrap_or_else(|| "?".to_string())
                        ));
                    }
                    for root in &diff.roots
                    {
                        for file in &root.added
                        {
                            ui.label(format!("  + {}", file.path));
                        }
                        for file in &root.removed
                        {
                            ui.label(format!("  - {}", file.path));
                        }
                        for change in &root.changed
                        {
                            ui.label(format!("  ~ {}", change.path));
                        }
                    }
                }
            }
            let active: Vec<&SaveSession> = sessions
                .iter()
                .filter(|session| session.state != "finalized")
                .collect();
            if active.is_empty()
            {
                ui.weak("No interrupted save session.");
            }
            else
            {
                let warn = ui.visuals().warn_fg_color;
                for session in &active
                {
                    ui.colored_label(
                        warn,
                        format!(
                            "Interrupted: {} (set {}, state {})",
                            session.session_id, session.save_set, session.state
                        ),
                    );
                }
                if ui
                    .button("Recover interrupted session")
                    .on_hover_text(
                        "Capture the progress made in the game, then restore the pre-session live saves",
                    )
                    .clicked()
                {
                    recover = true;
                }
            }
            for session in sessions.iter().take(SESSION_LIST_LIMIT)
            {
                ui.weak(format!(
                    "{}  set={}  state={}{}{}",
                    session.session_id,
                    session.save_set,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!("  exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            "  +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                ));
            }
            if refresh
            {
                self.refresh_save_sessions();
            }
            if create
            {
                self.create_save_set_from_live();
            }
            if let Some(set) = bind
            {
                self.bind_save_set(&set);
            }
            if capture
            {
                self.capture_bound_save_set();
            }
            if unbind
            {
                self.unbind_save_set();
            }
            if recover
            {
                self.request_recover_save_sessions();
            }
            if let Some(name) = load_set
            {
                match read_save_set_index(&self.game_root(), &name)
                {
                    Ok(index) =>
                    {
                        self.save_panel.diff_from =
                            index.revisions.first().map(|revision| revision.id.clone());
                        self.save_panel.diff_to = index
                            .active
                            .clone()
                            .or_else(|| index.revisions.last().map(|revision| revision.id.clone()));
                        self.save_panel.detail = Some(index);
                        self.save_panel.diff_report = None;
                        self.last_error = None;
                    }
                    Err(err) => self.record_error(err),
                }
            }
            if let Some(set) = import_snapshot
            {
                self.import_snapshot_from_ui(&set);
            }
            if let Some((set, revision)) = link_artifact
            {
                self.link_artifact_from_ui(&set, &revision);
            }
            if let Some((set, revision, provider, path)) = unlink_artifact
            {
                self.unlink_artifact_from_ui(&set, &revision, &provider, &path);
            }
            if run_diff
                && let (Some(index), Some(from), Some(to)) = (
                    self.save_panel.detail.as_ref(),
                    self.save_panel.diff_from.as_deref(),
                    self.save_panel.diff_to.as_deref(),
                )
            {
                match diff_save_revisions(&self.game_root(), &index.name, from, to)
                {
                    Ok(diff) => self.save_panel.diff_report = Some(diff),
                    Err(err) => self.record_error(err),
                }
            }
        });
    }

    fn health_update_status_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Update status (library)", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Read cache")
                    .on_hover_text("Reload the last `update check` results")
                    .clicked()
                {
                    self.refresh_update_status();
                }
                if ui
                    .button("Check now")
                    .on_hover_text("Query every confirmed update source")
                    .clicked()
                {
                    self.check_updates_now(ui.ctx());
                }
                if ui
                    .button("Detect sources")
                    .on_hover_text(
                        "Scan readmes and notes for Nexus/GitHub links; stored unconfirmed",
                    )
                    .clicked()
                {
                    self.request_detect_all_update_sources();
                }
                let has_batch = self
                    .update.last_batch
                    .as_ref()
                    .map(|batch| batch.items.iter().any(|item| item.status.starts_with("applied")))
                    .unwrap_or(false);
                if ui
                    .add_enabled(has_batch, egui::Button::new("Roll back last batch"))
                    .on_hover_text(
                        "Restore every mod applied by the newest update batch",
                    )
                    .clicked()
                {
                    self.request_rollback_update_batch();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Check scope");
                let previous = self.update.scope.clone();
                egui::ComboBox::from_id_salt("update_scope")
                    .selected_text(
                        if self.update.scope == "profile"
                        {
                            "Active profile"
                        }
                        else
                        {
                            "Whole imported library"
                        },
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.update.scope,
                            "library".to_string(),
                            "Whole imported library",
                        );
                        ui.selectable_value(
                            &mut self.update.scope,
                            "profile".to_string(),
                            "Active profile",
                        );
                    });
                if self.update.scope != previous
                {
                    self.save_update_check_settings();
                }
            });
            if ui
                .checkbox(
                    &mut self.update.on_start,
                    "Check when the manager starts",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .add(
                    egui::DragValue::new(&mut self.update.interval_minutes)
                        .range(0..=MAX_UPDATE_INTERVAL_MINUTES)
                        .suffix(" min between automatic checks"),
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .checkbox(
                    &mut self.update.stop_on_error,
                    "Update all stops at the first failure",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            ui.weak(
                "Saved to the user config; schedule and scope changes apply on the next \
                 manager start.",
            );
            let nexus_source = nexus_api_key().source;
            match nexus_source
            {
                "none" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key not configured; `update auth set` enables Nexus checks.",
                    );
                }
                "environment" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key comes from the environment; prefer `update auth set` \
                         so it lives in Windows Credential Manager.",
                    );
                }
                _ =>
                {
                    ui.weak("Nexus API key: configured in Windows Credential Manager");
                }
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.nexus_key_input)
                        .password(true)
                        .hint_text("Nexus API key")
                        .desired_width(WIDE_FIELD_WIDTH),
                );
                if ui.button("Save key").clicked()
                {
                    self.save_nexus_key_from_ui();
                }
                if ui.button("Clear key").clicked()
                {
                    self.clear_nexus_key_from_ui();
                }
            });
            if !self.update.batches.is_empty()
            {
                egui::CollapsingHeader::new(format!(
                    "Recent batches ({})",
                    self.update.batches.len()
                ))
                .id_salt("update_batches")
                .default_open(false)
                .show(ui, |ui| {
                    let mut rollback: Option<String> = None;
                    for batch in self.update.batches.iter().take(HEALTH_LIST_LIMIT)
                    {
                        ui.horizontal(|ui| {
                            ui.monospace(batch.batch_id.as_str());
                            ui.label(batch.status.as_str());
                            let applied = batch
                                .items
                                .iter()
                                .filter(|item| item.status.starts_with("applied"))
                                .count();
                            ui.weak(format!(
                                "{applied}/{} applied",
                                batch.items.len()
                            ));
                            if applied > 0
                                && ui
                                    .small_button("Roll back")
                                    .on_hover_text(
                                        "Restore this batch's applied mods to their captured versions",
                                    )
                                    .clicked()
                            {
                                rollback = Some(batch.batch_id.clone());
                            }
                        });
                    }
                    if let Some(batch_id) = rollback
                    {
                        self.request_rollback_batch_id(&batch_id);
                    }
                });
            }
            let Some(cache) = self.update.status.as_ref() else {
                ui.weak("No update check has run yet.");
                return;
            };
            if cache.is_empty()
            {
                ui.weak("No update cache entries. Run Check now.");
                return;
            }
            let mut rows: Vec<&UpdateCheckItem> = cache.values().collect();
            rows.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
            let warn = ui.visuals().warn_fg_color;
            for item in rows
            {
                ui.horizontal(|ui| {
                    ui.monospace(item.mod_id.as_str());
                    let color = if item.status == "update-available"
                    {
                        warn
                    }
                    else
                    {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(color, item.status.as_str());
                    let current = item.current_version.as_deref().unwrap_or("(unknown)");
                    ui.label(format!("{current} → {}", item.latest_version));
                    ui.weak(format!("[{}]", item.source_kind));
                });
                if let Some(evidence) = item.evidence.as_deref()
                {
                    ui.weak(evidence);
                }
            }
        });
    }
}
