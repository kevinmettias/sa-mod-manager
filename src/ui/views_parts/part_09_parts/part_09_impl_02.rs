
impl SanAndreasModUi
{

    pub(super) fn run_panel(&mut self, ui: &mut egui::Ui)
    {
        self.run_panel_launch_options(ui);
        self.run_panel_vfs(ui);
        ui.collapsing("Environment (isolated build; verify before play)", |ui| {
            let profile = self.selected_profile.clone();
            let build_progress = self
                .environment_progress
                .as_ref()
                .and_then(|slot| slot.lock().ok())
                .and_then(|guard| guard.clone());
            let status = self
                .environment
                .as_ref()
                .filter(|(name, _)| name == &profile)
                .map(|(_, status)| status.clone());
            let built = status.as_ref().map(|status| status.built).unwrap_or(false);
            match status.as_ref().filter(|status| status.built)
            {
                Some(status) => self.environment_built_panel(ui, status),
                None =>
                {
                    ui.weak(
                        "No environment built for this profile. Build one to play without \
                         writing to the Steam folder.",
                    );
                }
            }
            if let Some(progress) = &build_progress
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} / {} file(s)",
                        progress.phase, progress.files_done, progress.files_total
                    ));
                    if progress.files_total > 0
                    {
                        let fraction = (progress.files_done as f32
                            / progress.files_total as f32)
                            .clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                            .desired_width(PROGRESS_BAR_WIDE),
                        );
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .button(if built { "Rebuild" } else { "Build" })
                    .on_hover_text(
                        "Builds an isolated game root: base files are copied, and large assets \
                         are block-cloned where the volume supports it; no hardlinks",
                    )
                    .clicked()
                {
                    self.build_environment_now(ui.ctx());
                }
                if ui
                    .add_enabled(built, egui::Button::new("Verify"))
                    .on_hover_text("Check the environment against its manifest")
                    .clicked()
                {
                    self.verify_environment_now(ui.ctx());
                }
                if ui
                    .add_enabled(built, egui::Button::new("Launch isolated"))
                    .on_hover_text(
                        "Run the environment's own executable. Hardlinked base assets share \
                         storage with the install, so an in-place write can reach it; use \
                         --copy for a full barrier",
                    )
                    .clicked()
                {
                    if !self.request_managed_environment_launch(ui.ctx()) && built
                    {
                        self.launch_environment_now();
                    }
                }
                if ui
                    .add_enabled(built, egui::Button::new("Delete"))
                    .on_hover_text("Move the environment to the manager trash")
                    .clicked()
                {
                    self.request_delete_environment();
                }
            });
            if let Some(summary) = &self.summaries.environment_verify
            {
                ui.monospace(summary);
            }
        });
        ui.checkbox(
            &mut self.profile_panel.activate,
            "Activate managed ModLoader profile for this launch",
        )
        .on_hover_text(
            "Writes Profile = SAMM_<profile> into the journaled modloader.ini so a launch that \
             does not pass -modprof still uses this profile's priorities and IgnoreMods.",
        );
        ui.checkbox(
            &mut self.force_preflight,
            "Override preflight blockers for this launch (force)",
        )
        .on_hover_text(
            "Materialize even when package review, compatibility rules, library drift or \
             dependency checks block the run. Each override is recorded in the run journal, \
             matching `prepare-run --force`.",
        );
        let mut check_preflight = false;
        ui.horizontal(|ui| {
            check_preflight = ui
                .button("Check preflight")
                .on_hover_text("Review package shapes and semantic compatibility before launching")
                .clicked();
            if ui
                .button("Preview changes")
                .on_hover_text("Count files, sizes and overwritten destinations without writing")
                .clicked()
            {
                self.preview_run_plan();
            }
        });
        if check_preflight
        {
            self.check_preflight();
        }
        if let Some(summary) = self.summaries.preflight.clone()
        {
            if self.preflight_blocked
            {
                ui.colored_label(ui.visuals().warn_fg_color, summary);
            }
            else
            {
                ui.monospace(summary);
            }
        }
        if let Some(summary) = self.summaries.run_plan.clone()
        {
            ui.monospace(summary);
        }
        let skip_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("skip_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Files skipped in this profile", |ui| {
            let mut remove: Option<String> = None;
            for pattern in &skip_patterns
            {
                ui.horizontal(|ui| {
                    ui.monospace(pattern);
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_skip_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.skip_pattern)
                        .hint_text("script.cs or CLEO/optional/*"),
                );
                if ui.button("Skip file").clicked()
                {
                    self.add_skip_pattern();
                }
            });
        });
        let ignore_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("ignore_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Files hidden from ModLoader (IgnoreFiles)", |ui| {
            let mut remove: Option<String> = None;
            for pattern in &ignore_patterns
            {
                ui.horizontal(|ui| {
                    ui.monospace(pattern);
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_ignore_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.ignore_pattern)
                        .hint_text("weapon.dat or *.dff"),
                );
                if ui.button("Ignore file").clicked()
                {
                    self.add_ignore_pattern();
                }
            });
        });
        let winners: Vec<(String, String)> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("winners"))
            .and_then(serde_json::Value::as_object)
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(pattern, winner)| {
                        winner.as_str().map(|winner| (pattern.clone(), winner.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Per-file winners", |ui| {
            let enabled_ids: BTreeSet<String> = self
                .state
                .selected_profile
                .as_ref()
                .map(|profile| {
                    profile
                        .mods
                        .iter()
                        .filter(|entry| entry.enabled)
                        .map(|entry| entry.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let mut remove: Option<String> = None;
            for (pattern, winner) in &winners
            {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{pattern} = {winner}"));
                    if !enabled_ids.iter().any(|id| id.eq_ignore_ascii_case(winner))
                    {
                        ui.colored_label(ui.visuals().warn_fg_color, "not enabled")
                            .on_hover_text(
                                "No enabled mod by this id copies the file, so preflight blocks \
                                 the run until the winner is enabled or cleared.",
                            );
                    }
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_file_winner(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_pattern)
                        .hint_text("modloader/Mod/file.dat"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_mod)
                        .hint_text("mod-id"),
                );
                if ui.button("Set winner").clicked()
                {
                    self.add_file_winner();
                }
            });
        });
        let patches = list_profile_patches(&self.game_root(), &self.selected_profile)
            .unwrap_or_default();
        ui.collapsing("Profile patches (applied after copies)", |ui| {
            let mut remove: Option<String> = None;
            for (target, operations) in &patches
            {
                let count = operations.as_array().map(Vec::len).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.monospace(format!("{target} ({count} op(s))"));
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(target.clone());
                    }
                });
            }
            if let Some(target) = remove
            {
                self.remove_profile_patches_for_target(&target);
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("patch-operation")
                    .selected_text(&self.inputs.patch.operation)
                    .show_ui(ui, |ui| {
                        for operation in PATCH_OPERATIONS
                        {
                            ui.selectable_value(
                                &mut self.inputs.patch.operation,
                                operation.to_string(),
                                operation,
                            );
                        }
                    });
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.target)
                        .hint_text("data/settings.ini"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.match_text)
                        .hint_text("match text"),
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.line)
                        .hint_text("replacement line"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.key).hint_text("key"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.value).hint_text("value"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.section)
                        .hint_text("[section]"),
                );
            });
            if ui
                .button("Add patch")
                .on_hover_text(
                    "set/remove-key understand key=value, key: value and token tables; \
                     section scopes INI keys",
                )
                .clicked()
            {
                self.add_profile_patch_from_inputs();
            }
        });
        let mut take_setting: Option<String> = None;
        ui.collapsing("Preset remix (settings from a losing provider)", |ui| {
            ui.weak(
                "Take chosen key=value settings from a losing provider's copy; they run                  as patches after the winner is written.",
            );
            ui.horizontal(|ui| {
                if ui
                    .button("Find configs")
                    .on_hover_text(
                        "List the profile's key=value configs (ReShade/ENB presets, ini/cfg) with setting counts",
                    )
                    .clicked()
                {
                    self.load_profile_configs();
                }
                if let Some(configs) = self.profile_panel.configs.as_ref()
                {
                    ui.weak(format!("{} config(s) listed", configs.len()));
                }
            });
            if let Some(configs) = self.profile_panel.configs.as_ref()
            {
                let rows: Vec<(String, String, usize)> = configs
                    .iter()
                    .map(|config| {
                        (
                            config.target.clone(),
                            config.providers.join(", "),
                            config.settings,
                        )
                    })
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("preset_config_list")
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (target, providers, settings) in rows
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("use").clicked()
                                {
                                    self.inputs.preset.target = target.clone();
                                }
                                ui.monospace(format!(
                                    "{target} [{providers}] {settings} setting(s)"
                                ));
                            });
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.target)
                        .hint_text("game-relative config"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.from)
                        .hint_text("losing mod-id"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.only)
                        .hint_text("only: Section/Key, Key, Section/* (comma-separated)"),
                );
                if ui.button("Preview differences").clicked()
                {
                    self.preview_preset_difference();
                }
                if ui
                    .button("Mix into patches")
                    .on_hover_text(
                        "Record the chosen settings from the losing provider as profile patches",
                    )
                    .clicked()
                {
                    self.mix_preset_from_inputs();
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.plan)
                        .hint_text("recipe file (preset mix-plan JSON)"),
                );
                if ui
                    .button("Apply recipe")
                    .on_hover_text(
                        "Record every pick's settings from the recipe, in order (later picks win)",
                    )
                    .clicked()
                {
                    self.mix_preset_from_recipe();
                }
            });
            if let Some(difference) = self.preset_diff.as_ref()
            {
                ui.separator();
                ui.monospace(format!(
                    "{}: winner {} / overlay {} ({} differing)",
                    difference.target,
                    difference.base_mod,
                    difference.overlay_mod,
                    difference.differences.len()
                ));
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for setting in &difference.differences
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("Take").clicked()
                                {
                                    take_setting = Some(setting.identity.clone());
                                }
                                ui.monospace(preset_difference_label(setting));
                            });
                        }
                    });
            }
        });
        if let Some(identity) = take_setting
        {
            self.take_preset_setting(&identity);
        }
        ui.horizontal(|ui| {
            if ui
                .button("Clean selected")
                .on_hover_text("Delete the selected run's materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_selected();
            }
            if ui.button("Check status").clicked()
            {
                self.refresh_pending_runs();
            }
            if ui
                .button("Clean finished")
                .on_hover_text("Delete all finished runs' materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_finished();
            }
        });
        self.executables_editor(ui);
        ui.separator();
        self.overwrite_panel(ui);
        ui.separator();
        ui.heading("Temporary Files Cleanup");
        if self.pending_runs.is_empty()
        {
            ui.label("No temporary mod files are waiting for cleanup.");
        }
        else
        {
            let stale = count_pending_status(self, PendingRunStatus::Stale);
            let running = count_pending_status(self, PendingRunStatus::Running);
            let unknown = count_pending_status(self, PendingRunStatus::Unknown);
            let invalid = count_pending_status(self, PendingRunStatus::Invalid);
            ui.horizontal_wrapped(|ui| {
                summary_tile(ui, SummaryTile { label: "Finished", value: &stale.to_string() });
                summary_tile(ui, SummaryTile { label: "Running", value: &running.to_string() });
                summary_tile(ui, SummaryTile { label: "Unknown", value: &unknown.to_string() });
                summary_tile(ui, SummaryTile { label: "Invalid", value: &invalid.to_string() });
            });
            ui.label("Running games block cleanup. Finished runs can be cleaned safely from here.");
            let pending_runs = self.pending_runs.to_vec();
            egui::Grid::new("pending_run_grid")
                .striped(true)
                .min_col_width(PENDING_RUN_GRID_MIN_COL_WIDTH)
                .show(ui, |ui| {
                    ui.label("Status");
                    ui.label("PID");
                    ui.label("Detail");
                    ui.label("Cleanup record");
                    ui.label("");
                    ui.end_row();
                    for record in pending_runs
                    {
                        ui.monospace(record.status.to_string());
                        let pid = record
                            .pid
                            .map(|pid| pid.to_string())
                            .unwrap_or_else(|| "unknown".to_string());
                        ui.monospace(pid);
                        ui.label(&record.detail);
                        ui.monospace(record.journal.display().to_string());
                        if ui
                            .button("Clean")
                            .on_hover_text("Delete this run's materialized files (asks first)")
                            .clicked()
                        {
                            self.request_cleanup_record(record);
                        }
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        ui.heading("Game Infrastructure");
        infrastructure_grid(ui, &self.state.infrastructure);
    }
}

