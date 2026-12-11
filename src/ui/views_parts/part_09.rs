/// The run progress bar reserves 140 px.
const PROGRESS_BAR_WIDE: f32 = 140.0;

/// Returns `true` when the user clicked "Add to config" for this proposal.
enum ReadmeImportState
{
    Imported,
    NotImported,
}

impl ReadmeImportState
{
    fn is_imported(self) -> bool
    {
        return matches!(self, Self::Imported);
    }
}

fn should_show_readme_proposal_panel(ui: &mut egui::Ui, proposal: &ReadmeProposal, import_state: ReadmeImportState) -> bool
{
    let mut accepted = false;
    let evidence = format!(
        "{} line {}: {}",
        proposal.source_readme, proposal.line_number, proposal.evidence
    );
    ui.group(|ui| {
        // Header: title, confidence, state — and the action button, so a proposal
        // is one compact row plus its evidence, not a five-line stack.
        ui.horizontal(|ui| {
            ui.strong(readme_proposal_title(proposal));
            ui.weak(format!("{:.0}%", proposal.confidence * PERCENT_SCALE));
            ui.weak(proposal.review_state.to_string());
            if is_readme_proposal_actionable(proposal)
            {
                accepted = ui
                    .add_enabled(import_state.is_imported(), egui::Button::new("Add to config"))
                    .on_hover_text(
                        "Append this copy as an install root on the imported mod's config",
                    )
                    .on_disabled_hover_text("Import this package to the library first")
                    .clicked();
            }
        });
        ui.label(format!("→ {}", proposal.proposed_install));
        let clipped_evidence = clip_text(&evidence, README_EVIDENCE_CLIP);
        ui.small(clipped_evidence).on_hover_text(format!(
            "{evidence}\nNormalized: {}",
            proposal.normalized_text
        ));
        if !proposal.reasons.is_empty()
        {
            ui.small(format!("Why: {}", proposal.reasons.join("; ")));
        }
    });
    return accepted;
}

fn readme_proposal_title(proposal: &ReadmeProposal) -> String
{
    return match proposal.review_state
    {
        ReadmeProposalState::AutoSelected => format!("Ready {}", proposal.action),
        ReadmeProposalState::NeedsReview => format!("Review {}", proposal.action),
        ReadmeProposalState::WarningOnly => format!("Warning {}", proposal.action),
    };
}

/// Only a `copy` proposal with a concrete source and target maps to an install
/// root; relationship hints (requires/conflict/…) are informational only.
fn is_readme_proposal_actionable(proposal: &ReadmeProposal) -> bool
{
    return proposal.action == "copy" && proposal.source.is_some() && proposal.target.is_some();
}

/// One preset difference as a single line: identity plus both values with
/// their source line numbers, `(absent)` where only one side has the setting.
fn preset_difference_label(setting: &PresetDifference) -> String
{
    let value_label = |value: Option<&PresetValueAt>| match value
    {
        Some(value) => format!("{} (L{})", value.value, value.line),
        None => "(absent)".to_string(),
    };
    return format!(
        "{}: base {} / overlay {}",
        setting.identity,
        value_label(setting.base.as_ref()),
        value_label(setting.overlay.as_ref())
    );
}

impl SanAndreasModUi
{
    /// View, compare and edit every ModLoader mod's priority for this profile,
    /// and enable/disable them within ModLoader (priority 0). Edits persist per
    /// profile and are written to modloader.ini via Apply. Requires a content
    /// scan to know which mods are ModLoader mods.
    pub(super) fn modloader_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("ModLoader Priority");
        ui.label(
            "Order and compare ModLoader mods for this profile. Higher priority wins file \
             conflicts; priority 0 disables the mod in ModLoader — its files stay installed and it \
             still shows in the in-game Mod Configuration menu. These override the load-order \
             defaults and are applied automatically when you Play through the manager. Use Apply to \
             also write them into your active ModLoader profile for playing outside the manager.",
        );
        ui.separator();

        let Some(index) = &self.content.index else {
            ui.weak("Run Analyze content (left panel) to list ModLoader mods.");
            return;
        };
        let mut folders: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for entry in &index.entries
        {
            if entry.category == ContentCategory::ModLoader
            {
                if let Some(folder) = modloader_folder_of(&entry.target)
                {
                    folders.insert(folder);
                }
            }
        }
        if folders.is_empty()
        {
            ui.label("No ModLoader mods found in this profile's content.");
            return;
        }

        let priorities = self.modloader_priorities.as_ref();
        let mut rows: Vec<(String, i32)> = folders
            .iter()
            .map(|folder| {
                let priority = self
                    .modloader_overrides
                    .get(folder)
                    .copied()
                    .or_else(|| priorities.map(|table| table.for_folder(folder)))
                    .unwrap_or(MODLOADER_DEFAULT_PRIORITY);
                (folder.clone(), priority)
            })
            .collect();
        // Highest priority (runtime winner) first, then by name.
        rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

        let mut set_priority: Option<(String, i32)> = None;
        let mut apply = false;
        ui.horizontal(|ui| {
            if ui
                .button("Apply to modloader.ini")
                .on_hover_text("Write these priorities into modloader.ini's active profile")
                .clicked()
            {
                apply = true;
            }
            let overrides = self.modloader_overrides.len();
            if overrides > 0
            {
                ui.weak(format!("{overrides} override(s) set for this profile"));
            }
        });
        ui.separator();

        egui::Grid::new("modloader_priority_grid")
            .striped(true)
            .num_columns(MODLOADER_GRID_COLUMNS)
            .min_col_width(GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("On");
                ui.strong("Priority");
                ui.strong("ModLoader folder");
                ui.end_row();
                for (folder, priority) in &rows
                {
                    let mut enabled = *priority > 0;
                    if ui
                        .checkbox(&mut enabled, "")
                        .on_hover_text(
                            "Enabled in ModLoader — uncheck to set priority 0 (disabled, but still \
                             installed and shown in the in-game menu)",
                        )
                        .changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            if enabled
                            {
                                MODLOADER_DEFAULT_PRIORITY
                            }
                            else
                            {
                                MODLOADER_MIN_PRIORITY
                            },
                        ));
                    }
                    let mut value = *priority;
                    let response = ui.add_enabled(
                        *priority > 0,
                        egui::DragValue::new(&mut value)
                            .range(MODLOADER_MIN_PRIORITY..=MODLOADER_MAX_PRIORITY)
                            .speed(MODLOADER_PRIORITY_STEP),
                    );
                    if response.changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            value.clamp(MODLOADER_MIN_PRIORITY, MODLOADER_MAX_PRIORITY),
                        ));
                    }
                    ui.label(folder);
                    ui.end_row();
                }
            });

        if let Some((folder, priority)) = set_priority
        {
            self.set_modloader_priority(&folder, priority);
        }
        if apply
        {
            self.apply_modloader_priorities();
        }
    }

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
                Some(status) =>
                {
                    ui.label(format!("Built at {}", status.environment_root));
                    if let Some(manifest) = &status.manifest
                    {
                        ui.weak(format!(
                            "{} base files ({} linked, {} copied), {} overlay files, {}",
                            manifest.stats.base.files,
                            manifest.stats.base.linked,
                            manifest.stats.base.copied,
                            manifest.stats.overlay_files,
                            human_bytes(manifest.stats.copied_bytes)
                        ));
                        if !manifest.recipe_sha256.is_empty()
                        {
                            ui.weak(format!("recipe: {}", manifest.recipe_sha256));
                        }
                        if let Some(version) = manifest.game_version.as_deref()
                        {
                            ui.weak(format!("game version: {version}"));
                        }
                    }
                    ui.weak(if status.write_isolated
                    {
                        "Write isolation: no base file is hardlinked; each is copied or \
                         block-cloned, so an in-place write cannot reach the install."
                    }
                    else
                    {
                        "Write isolation: partial — this environment was built with --hardlink \
                         (shared storage); an in-place write can reach the base install. Rebuild \
                         without --hardlink for a full barrier."
                    });
                    if status.stale
                    {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            if status.game_version_changed
                            {
                                "The installed game version changed since this environment was \
                                 built; rebuild before launching."
                            }
                            else
                            {
                                "The profile changed since this environment was built; rebuild \
                                 before launching."
                            },
                        );
                    }
                    ui.weak(
                        "Launch verifies every file first; a tampered tree is refused so the \
                         base install cannot be written accidentally.",
                    );
                }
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
                        ui.add(
                            egui::ProgressBar::new(
                                (progress.files_done as f32
                                    / progress.files_total as f32)
                                    .clamp(0.0, 1.0),
                            )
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

    fn run_panel_launch_options(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Play Selected Profile");
        ui.separator();
        let active_count = selected_profile_entries(&self.state, &self.selected_profile)
            .iter()
            .filter(|entry| entry.enabled)
            .count();
        let profile_title = self.profile_label(&self.selected_profile);
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Profile", value: &profile_title });
            summary_tile(ui, SummaryTile { label: "Enabled mods", value: &active_count.to_string() });
            summary_tile(ui, SummaryTile { label: "Cleanup", value: if self.pending_runs.is_empty() { "clear" } else { "needed" } });
            summary_tile(ui, SummaryTile { label: "Readiness", value: readiness_label(self) });
        });
        ui.label(
            "The run target (play the profile or a tool) lives in the top toolbar. This tab \
             configures tools and cleans up the temporary files left after a run.",
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Deployment");
            let mut mode = self.deployment_mode();
            let previous = mode;
            egui::ComboBox::from_id_salt("deployment_mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Native,
                        DeploymentMode::Native.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Environment,
                        DeploymentMode::Environment.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Vfs,
                        DeploymentMode::Vfs.label(),
                    );
                });
            if mode != previous
            {
                self.set_deployment_mode(mode);
            }
            ui.weak(
                "Isolated launches build the environment first when it is missing",
            );
        });
        ui.horizontal(|ui| {
            ui.label("Saves");
            let names: Vec<String> =
                self.save_panel.sets.iter().map(|set| set.name.clone()).collect();
            let current = match &self.save_panel.launch
            {
                LaunchSaveSet::Default => "Default vault".to_string(),
                LaunchSaveSet::Shared => "Shared (unmanaged)".to_string(),
                LaunchSaveSet::Named(name) => name.clone(),
            };
            egui::ComboBox::from_id_salt("launch_save_set")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Default),
                            "Default vault (first use prompts)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Default;
                    }
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Shared),
                            "Shared (no managed saves)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Shared;
                    }
                    for name in names
                    {
                        let selected = matches!(
                            &self.save_panel.launch,
                            LaunchSaveSet::Named(current) if current == &name
                        );
                        if ui.selectable_label(selected, &name).clicked()
                        {
                            self.save_panel.launch = LaunchSaveSet::Named(name.clone());
                        }
                    }
                });
            ui.weak(
                "For the next environment, VFS or native launch; native Play is shared \
                 unless a set is selected",
            );
        });
        let mut allow_cloud = self.allow_cloud;
        if ui
            .checkbox(
                &mut allow_cloud,
                "Allow a cloud-synced save root for managed launches",
            )
            .on_hover_text(
                "OneDrive and similar clients can race the managed save session. Enable this only \
                 after pausing sync or accepting the risk. The choice is saved for the Steam \
                 launch prompt too.",
            )
            .changed()
        {
            self.allow_cloud = allow_cloud;
            self.set_allow_cloud_saves(allow_cloud);
        }
    }

    fn run_panel_vfs(&mut self, ui: &mut egui::Ui)
    {
        let provider = vfs_provider_status();
        ui.collapsing("Virtual filesystem (USVFS provider)", |ui| {
            ui.weak(format!(
                "provider: available={} mount={} launch={} write_isolation={}",
                provider.available,
                provider.mount_supported,
                provider.launch_supported,
                provider.write_isolation_supported
            ));
            if let Some(reason) = &provider.reason
            {
                ui.weak(reason);
            }
            let isolation = provider.write_isolation_supported;
            if !isolation
            {
                ui.checkbox(
                    &mut self.vfs_accept_writes,
                    "I understand existing base and mod-source files can be written",
                );
                ui.weak(
                    "The provider redirects new files to a manager-owned overwrite \
                     directory, but in-place writes to existing files are not isolated. \
                     Mounted library sources are verified and reported as drift after the \
                     run; use an isolated environment when write isolation is required.",
                );
            }
            let writable = isolation || self.vfs_accept_writes;
            if ui
                .add_enabled(
                    provider.available
                        && provider.mount_supported
                        && provider.launch_supported
                        && writable,
                    egui::Button::new("Launch through VFS"),
                )
                .on_hover_text(
                    "Mount the profile's overlay plan and launch the game through the \
                     provider; waits for the game to exit",
                )
                .clicked()
            {
                self.start_vfs_launch(ui.ctx());
            }
            ui.weak("Experimental; verify the game and logs before relying on it.");
        });
    }

    /// Manage external run targets (MO2's executables): list the configured
    /// tools with a Remove button, and a form to add a new one.
    fn executables_editor(&mut self, ui: &mut egui::Ui)
    {
        egui::CollapsingHeader::new("Run targets / tools")
            .id_salt("executables_editor")
            .show(ui, |ui| {
                ui.label(
                    "Configure external tools (map editors, IMG tools, a CLEO debugger, or the \
                     game with custom args) to launch from the dropdown above.",
                );
                if self.executables.is_empty()
                {
                    ui.weak("No tools configured yet.");
                }
                else
                {
                    let mut remove_index = None;
                    for (index, tool) in self.executables.iter().enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.strong(&tool.name);
                            ui.monospace(&tool.path);
                            if !tool.args.is_empty()
                            {
                                ui.weak(format!("args: {}", tool.args));
                            }
                            if ui.button("Remove").clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index
                    {
                        self.remove_executable(index);
                    }
                }
                ui.separator();
                ui.label("Add a tool");
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add_sized(
                        [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_name),
                    );
                    ui.label("Args");
                    ui.add_sized(
                        [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_args)
                            .hint_text("-optional -flags"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Path");
                    ui.add_sized(
                        [TOOL_PATH_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_path)
                            .hint_text("full path to a .exe"),
                    );
                    if ui.button("Browse…").clicked()
                    {
                        self.browse_tool_path();
                    }
                    if ui.button("Add").clicked()
                    {
                        self.add_executable();
                    }
                });
            });
    }

    /// MO2's "overwrite": game-folder files under mod areas that no enabled mod
    /// provides — installed by hand or left by a tool. Computed on the last
    /// content scan; the manager never touches these, so they persist across runs.
    fn overwrite_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Unmanaged Files (Overwrite)");
        if self.content.index.is_none()
        {
            ui.weak("Run Analyze content (left panel) to detect unmanaged files.");
            return;
        }
        if self.overwrite_files.is_empty()
        {
            ui.label(
                "No unmanaged files under modloader/ or cleo/ — everything there is provided by an \
                 enabled mod or is loader infrastructure.",
            );
            return;
        }
        ui.label(format!(
            "{} file(s) under modloader/ or cleo/ that no enabled mod in this profile provides. \
             Installed manually or left by a tool — the manager does not touch them.",
            self.overwrite_files.len()
        ));
        egui::ScrollArea::vertical()
            .id_salt("overwrite_files")
            .auto_shrink([false, true])
            .max_height(OVERWRITE_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for file in self
                    .overwrite_files
                    .iter()
                    .take(OVERWRITE_VISIBLE_FILE_LIMIT)
                {
                    ui.monospace(file);
                }
                if self.overwrite_files.len() > OVERWRITE_VISIBLE_FILE_LIMIT
                {
                    ui.weak(format!(
                        "{} more not shown",
                        self.overwrite_files.len() - OVERWRITE_VISIBLE_FILE_LIMIT
                    ));
                }
            });
    }
}
