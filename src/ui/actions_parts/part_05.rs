
impl SanAndreasModUi
{
    /// Solve the profile's ordering constraints (catalog + per-mod
    /// `priority_above`) and write the result. Mirrors `load-order --apply`;
    /// the constraint evidence stays in the CLI/JSON report.
    pub(super) fn solve_load_order(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match apply_load_order(&game_root, &profile)
        {
            Ok(report) => {
                self.last_error = None;
                let moved = report
                    .order
                    .iter()
                    .filter(|entry| entry.current_order != entry.suggested_order)
                    .count();
                let applied = report
                    .constraints
                    .iter()
                    .filter(|constraint| constraint.status == "applied")
                    .count();
                self.status = format!(
                    "{profile}: load order solved ({moved} moved, {applied} constraint(s) applied)"
                );
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Recompute the doctor report on demand. The Health tab calls this when it is
    /// opened or when the user presses Refresh; other views never pay the cost.
    pub(super) fn refresh_doctor(&mut self)
    {
        match collect_doctor_report(&self.game_root())
        {
            Ok(report) => {
                self.doctor = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.doctor = None;
                self.last_error = Some(err.to_string());
            }
        }
    }

    pub(super) fn refresh_bootstrap(&mut self)
    {
        self.bootstrap_report = Some(collect_bootstrap_report(&self.game_root()));
    }

    /// Build an OpenIV package scaffold for a GTA IV mod (the CLI's
    /// `oiv export`). The manager never edits the RPF itself: the user applies
    /// the package in OpenIV.
    pub(super) fn export_oiv_from_ui(&mut self)
    {
        let mod_id = self.inputs.oiv_mod_id.trim().to_string();
        if mod_id.is_empty()
        {
            self.status = "pick a mod for the OpenIV package".to_string();
            return;
        }
        let mut archive = self.inputs.oiv_archive.trim().to_string();
        let destination = self.inputs.oiv_destination.trim().to_string();
        let game_root = self.game_root();
        // Accept an absolute .rpf path under the install; the package assembly
        // needs the archive relative to the game root.
        let typed = PathBuf::from(&archive);
        if typed.is_absolute()
            && let Ok(relative) = typed.strip_prefix(&game_root)
        {
            archive = relative.display().to_string().replace('\\', "/");
        }
        let request = OivExportRequest {
            game_root: &game_root,
            mod_id: &mod_id,
            archive: &archive,
            destination: &destination,
            source_subdir: None,
            output: None,
            includes: &[],
            all_files: self.inputs.oiv_all_files,
        };
        match export_oiv(request)
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!(
                    "OpenIV package: {} (apply it manually in OpenIV)",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Record the selected folder in the instance registry so it can be switched
    /// to by id later (`games --register` from the UI).
    pub(super) fn register_current_install(&mut self)
    {
        let game_root = self.game_root();
        let Some(install) = discover_install_at(&game_root) else {
            self.status = "no supported game install at the selected folder".to_string();
            return;
        };
        match register_installs(std::slice::from_ref(&install))
        {
            Ok(Some(path)) => {
                self.last_error = None;
                self.status = format!(
                    "registered {} in {}",
                    install.display_name,
                    path.display()
                );
            }
            Ok(None) => {
                self.status =
                    "install registry unavailable (no manager config directory)".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Drop one entry from the instance registry (the game files stay put).
    pub(super) fn forget_instance(&mut self, id: &str)
    {
        match unregister_instance(id)
        {
            Ok(true) => {
                self.last_error = None;
                self.status = format!("forgot registered install {id}");
            }
            Ok(false) => {
                self.status = format!("install {id} was not registered");
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Roll back a permanently-installing transaction that crashed mid-way
    /// (the CLI's `recover`). Asks first; the journal drives the rollback.
    pub(super) fn request_recover_install(&mut self)
    {
        let game_root = self.game_root();
        match interrupted_install(&game_root)
        {
            Ok(Some(lock)) => self.request_confirm(PendingConfirm {
                title: "Recover interrupted install".to_string(),
                message: format!(
                    "Roll back transaction {} from its journal and clear the install lock? \
                     The game folder returns to its pre-install state.",
                    lock.txid
                ),
                confirm_label: "Recover".to_string(),
                action: ConfirmAction::RecoverInstall,
            }),
            Ok(None) => self.status = "no interrupted install to recover".to_string(),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn recover_install_now(&mut self)
    {
        let game_root = self.game_root();
        match recover_interrupted_install(&game_root)
        {
            Ok(Some(txid)) => {
                self.last_error = None;
                self.status = format!("recovered interrupted install {txid}");
                self.refresh();
                self.refresh_doctor();
            }
            Ok(None) => {
                self.status = "no interrupted install to recover".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Apply the same safe fixes as `doctor --fix`: prune stale managed
    /// ModLoader profiles (journaled) and apply catalog fixes (IgnoreFiles and
    /// priority constraints) to the active profile. Never deletes mod files.
    pub(super) fn apply_doctor_fixes(&mut self)
    {
        let game_root = self.game_root();
        // These fixes are SA-specific (ModLoader profiles, IgnoreFiles,
        // per-folder priorities); other adapters use different mechanics.
        let sa_install = discover_install_at(&game_root)
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !sa_install
        {
            self.status = "no SA-specific safe fixes apply to this install".to_string();
            return;
        }
        let profile = read_active_profile(&game_root);
        let result = (|| -> Result<Vec<String>, AppError> {
            let _run_lock = acquire_run_lock(&game_root)?;
            let mut notes = Vec::new();
            let prune = prune_stale_managed_profiles(&game_root)?;
            if let Some(content) = prune.rendered
            {
                let ini = game_root.join("modloader").join("modloader.ini");
                let journal = rewrite_game_file_journaled(
                    &game_root,
                    &ini,
                    &content,
                    "modloader-prune",
                )?;
                notes.push(format!(
                    "pruned stale ModLoader profiles (journal {})",
                    journal.display()
                ));
            }
            notes.extend(apply_compat_fixes(&game_root, &profile)?);
            return Ok(notes);
        })();
        match result
        {
            Ok(notes) => {
                self.last_error = None;
                self.status = if notes.is_empty() {
                    "no safe doctor fixes were needed".to_string()
                } else {
                    format!("fixed {}: {}", profile, notes.join("; "))
                };
                self.refresh();
                self.refresh_doctor();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Load restorable trash batches for the Health tab. Reads only manifests and
    /// sizes, so it can run on demand rather than every frame.
    pub(super) fn refresh_trash(&mut self)
    {
        self.trash_checked = true;
        match list_trash(&self.game_root())
        {
            Ok(batches) => {
                self.trash_batches = batches;
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_restore_trash(&mut self, batch_name: &str)
    {
        let Some(batch) = self
            .trash_batches
            .iter()
            .find(|batch| batch.name == batch_name)
        else {
            return;
        };
        let count = batch.entries.len();
        let replace = if self.force_trash_restore
        {
            ", replacing files that exist now"
        }
        else
        {
            ""
        };
        self.request_confirm(PendingConfirm {
            title: "Restore trash".to_string(),
            message: format!(
                "Restore {count} item(s) from trash batch `{batch_name}` to their original locations{replace}?"
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreTrash(batch_name.to_string()),
        });
    }

    pub(super) fn restore_trash_batch(&mut self, batch_name: &str)
    {
        let game_root = self.game_root();
        let force = self.force_trash_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_trash(&game_root, batch_name, force));
        match result
        {
            Ok(restored) => {
                self.last_error = None;
                self.status = format!("restored {restored} item(s) from trash");
                self.refresh();
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_empty_trash(&mut self)
    {
        let count = self.trash_batches.len();
        self.request_confirm(PendingConfirm {
            title: "Empty trash".to_string(),
            message: format!(
                "Permanently delete {count} trash batch(es)? This cannot be undone."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::EmptyTrash,
        });
    }

    pub(super) fn empty_trash_now(&mut self)
    {
        let game_root = self.game_root();
        match empty_trash(&game_root, None)
        {
            Ok((batches, bytes)) => {
                self.last_error = None;
                self.status = format!(
                    "emptied {batches} trash batch(es), freed {}",
                    human_bytes(bytes)
                );
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_adopt(&mut self)
    {
        match collect_adopt_report(&self.game_root())
        {
            Ok(report) => {
                self.adopt_report = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.adopt_report = None;
                self.last_error = Some(err.to_string());
            }
        }
    }

    pub(super) fn refresh_saves(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let policy = resolve_save_policy(&game_root, &profile, &SavePolicyOverrides::default());
        let saves = match &policy.save_root
        {
            // Match the CLI: scan for the install's adapter (SA slots vs GTA IV
            // SGTA4xx / Saints Row), not the SA pattern only.
            Some(root) => scan_saves_for_adapter(root, policy.adapter).unwrap_or_default(),
            None => Vec::new(),
        };
        self.save_policy = Some(policy.clone());
        self.save_snapshots = list_save_snapshots(&policy.backup_dir);
        self.inputs.save_mode = policy.mode.label().to_string();
        self.inputs.save_root_input = policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.inputs.save_backup_dir_input = policy.backup_dir.display().to_string();
        self.inputs.save_retention_input = policy.retention.to_string();
        self.save_files = saves;
        self.save_provenance = save_history(&game_root);
    }

    pub(super) fn save_profile_save_policy_from_ui(&mut self)
    {
        let mode = match SaveBackupMode::from_name(&self.inputs.save_mode)
        {
            Some(mode) => mode,
            None => {
                self.status = "save mode must be off, snapshot, or prompt".to_string();
                return;
            }
        };
        let retention = if self.inputs.save_retention_input.trim().is_empty()
        {
            None
        }
        else
        {
            match self.inputs.save_retention_input.trim().parse::<usize>()
            {
                Ok(value) => Some(value),
                Err(_) => {
                    self.status = "retention must be a positive integer".to_string();
                    return;
                }
            }
        };
        let root = self.inputs.save_root_input.trim();
        let backup = self.inputs.save_backup_dir_input.trim();
        let overrides = SavePolicyOverrides {
            mode: Some(mode),
            save_root: (!root.is_empty()).then(|| PathBuf::from(root)),
            backup_dir: (!backup.is_empty()).then(|| PathBuf::from(backup)),
            retention,
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy saved");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn clear_profile_save_policy(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &SavePolicyOverrides::default())
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy cleared");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_restore_save_snapshot(&mut self, snapshot: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Restore save snapshot".to_string(),
            message: format!(
                "Overwrite live saves with snapshot `{snapshot}`? The current saves are copied first; a newer live save is refused unless 'Allow overwriting newer saves' is checked."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreSave(snapshot.to_string()),
        });
    }

    pub(super) fn restore_save_snapshot_now(&mut self, snapshot: &str)
    {
        let Some(policy) = self.save_policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.force_save_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_save_snapshot(&game_root, &policy, snapshot, force));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.status = format!(
                    "restored {} file(s) from {}",
                    result.restored, result.snapshot
                );
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn adopt_installed_state(&mut self)
    {
        let game_root = self.game_root();
        let name = self.inputs.adopt_profile.trim().to_string();
        let name = if name.is_empty() {
            format!("adopted-{}", unix_now())
        } else {
            name
        };
        let activate = self.inputs.adopt_activate;
        let merge = self.inputs.adopt_merge;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| apply_adopt(&game_root, &name, activate, merge));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.inputs.adopt_profile = result.profile.clone();
                self.status = format!(
                    "adopted {} folder(s) into profile {} ({} local package(s), {} already present)",
                    result.matched + result.local,
                    result.profile,
                    result.local,
                    result.skipped_existing
                );
                self.selected_profile = result.profile;
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Write the durable `report state` document through a save dialog, as
    /// Markdown or JSON by extension. Read-only: composes the profile, mods,
    /// preflight, conflicts, dependencies, baseline and trash picture.
    pub(super) fn export_state_report(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export state report")
            .set_file_name("state-report.md")
            .add_filter("Markdown", &["md"])
            .add_filter("JSON", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = (|| -> Result<PathBuf, AppError> {
            let report = collect_state_report(&game_root)?;
            let as_json = path
                .extension()
                .and_then(OsStr::to_str)
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false);
            let text = if as_json
            {
                let mut text = serde_json::to_string_pretty(&report)
                    .map_err(|err| AppError::Tool(format!("serialize state report: {err}")))?;
                text.push('\n');
                text
            }
            else
            {
                render_state_report_markdown(&report)
            };
            if let Some(parent) = path.parent()
            {
                fs::create_dir_all(parent)?;
            }
            write_text_atomic(&path, &text)?;
            return Ok(path);
        })();
        match result
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported state report: {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn snapshot_saves_now(&mut self)
    {
        self.refresh_saves();
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(policy) = self.save_policy.clone() else {
            return;
        };
        match snapshot_saves(&game_root, &profile, &policy, "manual-ui")
        {
            Ok(Some(snapshot)) => {
                self.status = format!("save snapshot: {}", snapshot.directory);
                self.last_error = None;
            }
            Ok(None) => {
                self.status = "save snapshot: none (disabled or no save files)".to_string();
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
        self.refresh_saves();
    }
}

impl SanAndreasModUi
{
    /// Load the profile's winner/loser conflict pairs for the center panel's
    /// order tools. One content scan per request, never per frame.
    pub(super) fn load_conflict_pairs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_mod_conflict_summary(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: {} conflict pair(s), {} shared external-tool target(s), {} copy-vs-step file(s)",
                    report.pairs.len(),
                    report.steps.shared,
                    report.cross_kind.len()
                );
                self.conflict_report = Some(report);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Move a pair's loser after its winner, then reload the pairs so the new
    /// order is reflected immediately.
    pub(super) fn prefer_conflict_pair(&mut self, winner: &str, loser: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match prefer_conflict_copy(&game_root, &profile, winner, loser)
        {
            Ok(()) => self.after_prefer_conflict(winner, loser),
            Err(err) => self.record_error(err),
        }
    }

    fn after_prefer_conflict(&mut self, winner: &str, loser: &str)
    {
        self.last_error = None;
        self.status = format!("{loser} now loads after {winner}");
        self.refresh();
        self.load_conflict_pairs();
    }

    /// Record which provider delivers a file that load order cannot decide (a
    /// copy-vs-step file or a runtime/bootstrap file shipped twice), then
    /// reload the panel so the decision shows immediately.
    pub(super) fn set_runtime_choice(&mut self, target: &str, provider: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(_) => self.after_runtime_choice(&profile, target, provider),
            Err(err) => self.record_error(err),
        }
    }

    fn after_runtime_choice(&mut self, profile: &str, target: &str, provider: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: use {provider} for {target}");
        self.load_conflict_pairs();
    }

    /// Forget a recorded decision for a file load order cannot settle, then
    /// reload the panel so the row shows as undecided again.
    pub(super) fn clear_runtime_choice(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared the decision for {target}");
                self.load_conflict_pairs();
            }
            Err(err) => self.record_error(err),
        }
    }
    /// Apply a `preset mix-plan` recipe to the deployed config: each pick names
    /// a losing provider and optional selectors, recorded in recipe order so a
    /// later pick wins for a key more than one provider changes.
    pub(super) fn mix_preset_from_recipe(&mut self)
    {
        let target = self.inputs.preset_target.trim().to_string();
        let plan_path = self.inputs.preset_plan.trim().to_string();
        if target.is_empty() || plan_path.is_empty()
        {
            self.status = "preset recipe needs a target and a recipe file".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let picks = match read_preset_mix_plan(Path::new(&plan_path))
        {
            Ok(picks) => picks,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = MixProfilePresetPlanRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            picks: &picks,
            dry_run: false,
        };
        match mix_profile_preset_plan(request)
        {
            Ok(plan) => self.preset_recipe_recorded(&profile, plan),
            Err(err) => self.record_error(err),
        }
    }

    fn preset_recipe_recorded(&mut self, profile: &str, plan: PresetProfileMixPlan)
    {
        let operations = plan.operations;
        let picks = plan.picks.len();
        let target = plan.target;
        self.last_error = None;
        self.status = format!(
            "{profile}: recorded {operations} setting(s) from {picks} provider(s) in {target}"
        );
        self.refresh();
    }

}
