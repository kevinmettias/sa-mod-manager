/// Browsing an IMG samples twenty entries; pruning edits fifty records.
const SAMPLE_BROWSE_LIMIT: usize = 20;
const PRUNE_RECORD_LIMIT: usize = 50;
type UiSaveRoots = (Vec<(String, PathBuf)>, Option<String>);

/// Which managed launch a request describes.
struct ManagedLaunchTarget
{
    backend: ManagedBackend,
    native: Option<NativeLaunchSettings>,
}

/// Whether a first-use vault copies the live saves or starts empty.
pub(crate) enum VaultStart
{
    InheritLive,
    Empty,
}

impl VaultStart
{
    fn inherits_live(self) -> bool
    {
        return matches!(self, VaultStart::InheritLive);
    }
}

/// The status note a version rollback earns when the active profile's built
/// environment has to be rebuilt to match.
fn rollback_environment_note(game_root: &std::path::Path, mod_id: &str) -> Option<String>
{
    let active = read_active_profile(game_root);
    if active.is_empty()
    {
        return None;
    }
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(&active)));
    let member = read_profile_json(&profile_path)
        .map(|profile| profile.mods.iter().any(|entry| entry.id == mod_id))
        .unwrap_or(false);
    if !member
        || !environment_status(game_root, &active)
            .map(|status| status.built)
            .unwrap_or(false)
    {
        return None;
    }
    return Some(match rebuild_environment(game_root, &active)
    {
        Ok(report) => format!(
            "; environment rebuilt ({} overlay files)",
            report.stats.overlay_files
        ),
        Err(err) => format!("; environment not rebuilt: {err}"),
    });
}

/// Record the outcome of a managed native run. A blocking managed launch does
/// not populate `game_child`, so the worker writes the outcome before cleanup.
fn record_native_run_outcome(
    game_root: &Path,
    active: &ActiveRun,
    status: &std::process::ExitStatus,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = if status.success()
    {
        (RUN_RESULT_SUCCESS, status.code())
    }
    else
    {
        (RUN_RESULT_GAME_ERROR, status.code())
    };
    let outcome = RunOutcome {
        version: 1,
        txid: active.txid.clone(),
        profile: active.profile.clone(),
        result: result.to_string(),
        exit_code,
        duration_ms: Some(
            finished_unix
                .saturating_sub(active.started_unix)
                .saturating_mul(MILLISECONDS_PER_SECOND),
        ),
        launch_args: active.launch_args.clone(),
        started_unix: active.started_unix,
        finished_unix,
    };
    if let Err(err) = write_run_outcome(&state_directory(game_root), &outcome)
    {
        log_warn!("could not record native run outcome: {err}");
    }
}


/// A managed launch to run: its profile, save set, adapter and roots.
struct ManagedLaunchPlan
{
    profile: String,
    save_set: String,
    adapter: Option<String>,
    roots: Vec<(String, PathBuf)>,
    target: ManagedLaunchTarget,
}

impl SanAndreasModUi
{
    /// Solve the profile's ordering constraints (catalog + per-mod
    /// `priority_above`) and write the result. Mirrors `load-order --apply`;
    /// the constraint evidence stays in the CLI/JSON report.
    /// Summarize a solved load order and refresh the mod list.
    fn show_load_order_solved(&mut self, profile: &str, report: &LoadOrderReport)
    {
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

    /// Show a recovered interrupted install and refresh the library and doctor views.
    fn show_install_recovered(&mut self, txid: &str)
    {
        self.last_error = None;
        self.status = format!("recovered interrupted install {txid}");
        self.refresh();
        self.refresh_doctor();
    
    }

    /// Show the safe doctor fixes that were applied.
    fn show_doctor_fixes(&mut self, profile: &str, notes: Vec<String>)
    {
        self.last_error = None;
        self.status = if notes.is_empty() {
            "no safe doctor fixes were needed".to_string()
        } else {
            format!("fixed {}: {}", profile, notes.join("; "))
        };
        self.refresh();
        self.refresh_doctor();
    
    }

    /// Summarize an update check and refresh the badges.
    fn show_update_check(&mut self, report: &UpdateCheckReport)
    {
        let updates = report
            .items
            .iter()
            .filter(|item| item.status == "update-available")
            .count();
        self.status = format!(
            "update check: {updates} update(s), {} skipped, {} error(s)",
            report.skipped.len(),
            report.errors.len()
        );
        self.last_error = if report.errors.is_empty()
        {
            None
        }
        else
        {
            Some(report.errors.join("; "))
        };
        self.refresh_update_status();
        self.refresh_update_badges();
    
    }

    /// Show a newly detected (unconfirmed) update source.
    fn show_detected_update_source(&mut self, mod_id: &str, report: &UpdateDetectReport)
    {
        let candidate = &report.candidates[0];
        self.status = format!(
            "detected {} source for {mod_id} from {} (unconfirmed); confirm it before checking",
            candidate.source.kind, candidate.evidence
        );
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }

    /// Show whether the readme compatibility heuristic stored a verdict.
    fn show_compat_heuristic_stored(&mut self, mod_id: &str, config_path: &Path)
    {
        let stored = read_mod_config_json(config_path)
            .map(|config| config.game_compatibility.is_some())
            .unwrap_or(false);
        self.status = if stored
        {
            format!(
                "readme compatibility heuristic stored for {mod_id} (unconfirmed, warn-only)"
            )
        }
        else
        {
            format!("no game-version statement found in {mod_id}'s readmes")
        };
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }

    /// Show a save snapshot imported from the Health tab.
    fn show_save_revision_imported(&mut self, provider: &str, set: &str, revision: &SaveSetRevision)
    {
        self.status = format!(
            "imported {provider} snapshot as revision {} ({} file(s))",
            revision.id, revision.file_count
        );
        self.last_error = None;
        self.save_panel.diff_report = None;
        if let Ok(index) = read_save_set_index(&self.game_root(), set)
        {
            self.save_panel.detail = Some(index);
        }
    
    }

    /// Show how many interrupted save sessions recovery completed.
    fn show_sessions_recovered(&mut self, reports: &[SaveSessionRecovery])
    {
        self.status =
            format!("recovered {} save session(s)", reports.len());
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }

    /// Show a save set created from the live saves.
    fn show_save_set_created(&mut self, created: &SaveSetSummary)
    {
        self.inputs.save.new_set.clear();
        self.status = format!(
            "created save set {} ({} revision(s))",
            created.name, created.revisions
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }

    /// Show that a profile was bound to a save set.
    fn show_save_set_bound(&mut self, profile: &str, set: &str)
    {
        self.status = format!("{profile} is bound to save set {set}");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }

    /// Show that a profile no longer binds a save set.
    fn show_save_set_unbound(&mut self, profile: &str)
    {
        self.status = format!("{profile} no longer binds a save set");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }

    /// Show a manual capture into the bound save set.
    fn show_save_set_captured(&mut self, set: &str, captured: &SaveSetRevision)
    {
        self.status = format!(
            "captured {} into save set {set}",
            captured.id
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }

    pub(super) fn solve_load_order(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match apply_load_order(&game_root, &profile)
        {
            Ok(report)=> self.show_load_order_solved(&profile, &report),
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
        let mod_id = self.inputs.oiv.mod_id.trim().to_string();
        if mod_id.is_empty()
        {
            self.status = "pick a mod for the OpenIV package".to_string();
            return;
        }
        let mut archive = self.inputs.oiv.archive.trim().to_string();
        let destination = self.inputs.oiv.destination.trim().to_string();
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
            all_files: self.inputs.oiv.all_files,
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
            Ok(Some(txid))=> self.show_install_recovered(&txid),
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
            let apply_compat_fixes_value = apply_compat_fixes(&game_root, &profile);
            notes.extend(apply_compat_fixes_value?);
            return Ok(notes);
        })();
        match result
        {
            Ok(notes)=> self.show_doctor_fixes(&profile, notes),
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

    /// Run the configured on-start/interval check. Both default to off, so this
    /// is inert unless the config opts in.
    pub(super) fn maybe_auto_check_updates(&mut self, ctx: &egui::Context)
    {
        if !self.update.auto_check_started
        {
            self.update.auto_check_started = true;
            self.update.last_check = Some(Instant::now());
            if crate::settings::update_check_on_start()
            {
                self.check_updates_now(ctx);
            }
            return;
        }
        if self.is_busy()
        {
            return;
        }
        let Some(interval) = crate::settings::update_check_interval() else {
            return;
        };
        let due = self
            .update.last_check
            .map(|last| last.elapsed() >= interval)
            .unwrap_or(true);
        if due
        {
            self.update.last_check = Some(Instant::now());
            self.check_updates_now(ctx);
        }
    }

    /// Check confirmed update sources off the UI thread, honoring the configured
    /// library/profile scope. Badges refresh from the cache when it finishes.
    pub(super) fn check_updates_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let profile_scope = crate::settings::update_check_scope() == "profile";
        self.spawn_task(ctx, "checking for updates", move || {
            TaskResult::UpdateCheck(if profile_scope
            {
                check_updates_in_profile(&game_root, &profile)
            }
            else
            {
                check_updates(&game_root)
            })
        });
    }

    pub(super) fn apply_update_check(
        &mut self,
        result: Result<UpdateCheckReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_update_check(&report),
            Err(err) => self.record_error(err),
        }
    }

    /// Scan one mod's readme/notes and store any Nexus/GitHub candidate
    /// unconfirmed. The user confirms it before a check queries it.
    pub(super) fn detect_update_source_now(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, Some(mod_id), DryRun::Apply)
        {
            Ok(report) if report.candidates.is_empty() =>
            {
                self.status = report
                    .skipped
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("no update source found for {mod_id}"));
            }
            Ok(report)=> self.show_detected_update_source(mod_id, &report),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn detect_mod_compat(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let config_path = state_directory(&game_root)
            .join("mods")
            .join(safe_name(mod_id))
            .join("mod.json");
        let config = match read_mod_config_json(&config_path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let Some(source_root) = config.source_root.clone().filter(|path| path.is_dir()) else {
            self.status = format!("{mod_id} has no extracted source to scan");
            return;
        };
        match apply_readme_compat_heuristic(&game_root, mod_id, &source_root)
        {
            Ok(())=> self.show_compat_heuristic_stored(mod_id, &config_path),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn clear_mod_compat(&mut self, mod_id: &str)
    {
        match set_mod_game_compatibility(&self.game_root(), mod_id, None)
        {
            Ok(_) =>
            {
                self.status = format!("cleared compatibility metadata for {mod_id}");
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn confirm_source_for_mod(&mut self, mod_id: &str)
    {
        match confirm_mod_update_source(&self.game_root(), mod_id)
        {
            Ok(Some(source)) =>
            {
                self.status = format!(
                    "confirmed {} update source for {mod_id}; run Check updates",
                    source.kind
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Ok(None) =>
            {
                self.status = format!("{mod_id} has no stored update source to confirm");
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn detect_all_update_sources_now(&mut self)
    {
        let game_root = self.game_root();
        match detect_update_sources(&game_root, None, DryRun::Apply)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "detected {} unconfirmed update source(s); {} mod(s) had none",
                    report.written.len(),
                    report.skipped.len()
                );
                self.last_error = None;
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_detect_all_update_sources(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Detect update sources".to_string(),
            message: "Scan every imported mod's readmes and notes for Nexus/GitHub links and \
                      store the candidates unconfirmed? No source is queried until you confirm it."
                .to_string(),
            confirm_label: "Detect".to_string(),
            action: ConfirmAction::DetectUpdateSources,
        });
    }

    pub(super) fn refresh_update_status(&mut self)
    {
        self.update.status = Some(read_update_cache(&self.game_root()));
        self.update.batches = list_update_batches(&self.game_root()).unwrap_or_default();
        self.update.last_batch = self.update.batches.first().cloned();
    }

    pub(super) fn request_rollback_update_batch(&mut self)
    {
        let Some(batch) = self.update.last_batch.as_ref() else {
            self.status = "no update batch to roll back".to_string();
            return;
        };
        let batch_id = batch.batch_id.clone();
        self.request_rollback_batch_id(&batch_id);
    }

    pub(super) fn request_rollback_batch_id(&mut self, batch_id: &str)
    {
        let Some(batch) = self
            .update.batches
            .iter()
            .find(|batch| batch.batch_id == batch_id)
            .or_else(|| {
                self.update.last_batch
                    .as_ref()
                    .filter(|batch| batch.batch_id == batch_id)
            })
        else
        {
            self.status = format!("batch {batch_id} is not loaded");
            return;
        };
        let applied: Vec<String> = batch
            .items
            .iter()
            .filter(|item| item.status.starts_with("applied"))
            .map(|item| item.mod_id.clone())
            .collect();
        if applied.is_empty()
        {
            self.status = format!("batch {batch_id} has no applied mods");
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Roll back update batch".to_string(),
            message: format!(
                "Restore {} mod(s) from batch `{batch_id}` to their captured versions? The \
                 active profile's environment is rebuilt when it contains them.",
                applied.len()
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackUpdateBatch(batch_id.to_string()),
        });
    }

    pub(super) fn rollback_update_batch_now(&mut self, batch_id: &str)
    {
        let game_root = self.game_root();
        match rollback_update_batch(&game_root, batch_id, Redeployment::Redeploy)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!("rolled back update batch {}", report.batch.batch_id);
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
                self.rescan_content();
                self.refresh_update_status();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Rebuild only the update badges from the last `update check` cache.
    pub(super) fn refresh_update_badges(&mut self)
    {
        let entries =
            super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let cache = read_update_cache(&self.game_root());
        let mut badges = BTreeMap::new();
        for entry in entries.iter().filter(|entry| entry.enabled)
        {
            let Some(item) = self
                .state
                .mods
                .iter()
                .find(|item| item.config.id == entry.id)
            else
            {
                continue;
            };
            let own = cache
                .get(&entry.id)
                .filter(|item| item.status == "update-available");
            let dependencies: Vec<String> = required_dependency_ids(&item.config)
                .into_iter()
                .filter(|dependency| {
                    cache
                        .get(dependency)
                        .map(|item| item.status == "update-available")
                        .unwrap_or(false)
                })
                .collect();
            if own.is_some() || !dependencies.is_empty()
            {
                badges.insert(
                    entry.id.clone(),
                    UiUpdateBadge {
                        own: own.is_some(),
                        latest: own.map(|item| item.latest_version.clone()),
                        dependencies,
                    },
                );
            }
        }
        self.content.updates = Some(badges);
    }

    /// Build a reviewable, profile-scoped update plan from the last check. The
    /// review modal decides whether to apply it; nothing is downloaded here.
    pub(super) fn plan_update_all(&mut self)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: None,
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status =
                    "no updates available for this profile; run Check updates first".to_string();
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = "Update all".to_string();
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Build a reviewable plan for one mod (and its out-of-date dependencies).
    pub(super) fn plan_update_mod(&mut self, mod_id: &str)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match build_update_plan(UpdatePlanRequest {
        game_root: &game_root,
        profile_name: &profile,
        mod_id: Some(mod_id),
        include_dependencies: true,
        profile_only: false,
    })
        {
            Ok(plan) if plan.items.is_empty() =>
            {
                self.update.plan = None;
                self.status = format!(
                    "no update is available for {mod_id}; run Check updates first"
                );
            }
            Ok(plan) =>
            {
                self.status = format!("update plan: {} mod(s) ready for review", plan.items.len());
                self.update.plan_title = format!("Update {mod_id}");
                self.update.plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn apply_pending_update_plan(&mut self, ctx: &egui::Context)
    {
        let Some(plan) = self.update.plan.take() else {
            return;
        };
        if self.is_busy()
        {
            self.update.plan = Some(plan);
            return;
        }
        let game_root = self.game_root();
        let plan_id = plan.plan_id.clone();
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<UpdateApplyProgress>,
        ));
        let worker_progress = progress.clone();
        self.update.progress = Some(progress);
        self.spawn_task(ctx, "applying updates", move || {
            let callback = |update: UpdateApplyProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
            };
            TaskResult::UpdateApply(apply_update_plan(UpdateApplyRequest {
                game_root: &game_root,
                plan_id: &plan_id,
                archives: &BTreeMap::new(),
                redeploy: true,
                stop_on_error: crate::settings::update_stop_on_error(),
                progress: Some(&callback),
            }))
        });
    }

    pub(super) fn apply_update_apply(
        &mut self,
        result: Result<UpdateApplyReport, AppError>,
    )
    {
        self.update.progress = None;
        match result
        {
            Ok(report) =>
            {
                let applied = report
                    .batch
                    .items
                    .iter()
                    .filter(|item| item.status == "applied")
                    .count();
                let mut status = format!(
                    "update batch {}: {applied}/{} applied",
                    report.batch.batch_id,
                    report.batch.items.len()
                );
                if let Some(environment) = &report.environment_rebuilt
                {
                    status.push_str(&format!("; environment rebuilt: {environment}"));
                }
                self.last_error = report
                    .batch
                    .items
                    .iter()
                    .find_map(|item| item.error.clone());
                self.update.last_batch = Some(report.batch.clone());
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
                self.rescan_content();
                self.refresh_update_status();
                self.status = status;
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Load one mod's captured rollback versions for the Versions tab.
    pub(super) fn load_mod_versions(&mut self, mod_id: &str)
    {
        let versions = list_mod_versions(&self.game_root(), mod_id).ok();
        if let Some(details) = self.mod_info.as_mut()
            && details.id == mod_id
        {
            details.versions = versions;
        }
    }

    pub(super) fn request_rollback_mod(&mut self, mod_id: &str, key: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Roll back mod version".to_string(),
            message: format!(
                "Restore imported mod {mod_id} from captured version {key}? The current version is captured first, so this is reversible; an active profile environment is rebuilt."
            ),
            confirm_label: "Roll back".to_string(),
            action: ConfirmAction::RollbackMod {
                mod_id: mod_id.to_string(),
                key: key.to_string(),
            },
        });
    }

    /// Persist the Health tab's update-check settings to the user config.
    /// Settings resolve once per process, so schedule and scope changes apply on
    /// the next manager start; the status says so.
    pub(super) fn save_update_check_settings(&mut self)
    {
        let updates = serde_json::json!({
            "update_check_scope": self.update.scope,
            "update_check_on_start": self.update.on_start,
            "update_check_interval_minutes": self.update.interval_minutes,
            "update_stop_on_error": self.update.stop_on_error,
        });
        match update_user_config(updates)
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!(
                    "saved update-check settings to {}; restart the manager to apply \
                     schedule and scope",
                    path.display()
                );
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn save_nexus_key_from_ui(&mut self)
    {
        let key = self.nexus_key_input.trim().to_string();
        if key.is_empty()
        {
            self.status = "enter a Nexus API key first".to_string();
            return;
        }
        match set_nexus_api_key(&key)
        {
            Ok(()) =>
            {
                self.nexus_key_input.clear();
                self.last_error = None;
                self.status =
                    "Nexus API key saved to Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn clear_nexus_key_from_ui(&mut self)
    {
        match clear_nexus_api_key()
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status =
                    "Nexus API key cleared from Windows Credential Manager".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn link_dev_folder_from_ui(&mut self)
    {
        let target = self.inputs.dev_link_target.trim().to_string();
        if target.is_empty()
        {
            self.status =
                "enter a game-relative target for the development folder".to_string();
            return;
        }
        let Some(source) = rfd::FileDialog::new()
            .set_title("Choose development folder")
            .pick_folder()
        else {
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match link_dev_folder(DevLinkRequest {
            game_root: &game_root,
            profile: &profile,
            source: &source,
            target: &target,
            id: None,
            source_subpath: None,
        })
        {
            Ok(report) =>
            {
                self.status = format!(
                    "linked {} ({} file(s)) to {}",
                    report.id, report.files, report.target
                );
                self.inputs.dev_link_target.clear();
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn unlink_artifact_from_ui(
        &mut self,
        set: &str,
        revision: &str,
        provider: &str,
        path: &Path,
    )
    {
        match unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactKey { provider, path },
        )
        {
            Ok(_) =>
            {
                self.status = format!("unlinked {provider} artifact from {revision}");
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn import_snapshot_from_ui(&mut self, set: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter a provider (for example input-lab or emulator)".to_string();
            return;
        }
        let Some(directory) = rfd::FileDialog::new()
            .set_title("Import snapshot directory")
            .pick_folder()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match import_save_revision(ImportSaveRevision {
            game_root: &self.game_root(),
            save_set: set,
            source_root: &directory,
            reason: "imported from the Health tab",
            source_label: &provider,
            label: None,
            tags: &[],
            provider: Some(&provider),
            format,
            make_active: true,
        })
        {
            Ok(revision)=> self.show_save_revision_imported(&provider, set, &revision),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn link_artifact_from_ui(&mut self, set: &str, revision: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter an artifact provider (for example input-lab)".to_string();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Link experiment artifact")
            .pick_file()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match link_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactLink {
                provider: &provider,
                format,
                path: &path,
            },
        )
        {
            Ok(artifact) =>
            {
                self.status = format!(
                    "linked {} artifact to {revision} ({})",
                    artifact.provider, artifact.sha256
                );
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_unlink_dev_package(&mut self, id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Unlink development package".to_string(),
            message: format!(
                "Remove `{id}` from every profile and move its local package record and mod \
                 config to the manager trash? The developer source folder is never touched."
            ),
            confirm_label: "Unlink".to_string(),
            action: ConfirmAction::UnlinkDevPackage(id.to_string()),
        });
    }

    pub(super) fn unlink_dev_package_now(&mut self, id: &str)
    {
        match unlink_dev_package(&self.game_root(), id, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "unlinked {} from {} profile(s){}",
                    report.id,
                    report.profiles.len(),
                    if report.package_removed
                    {
                        "; package and config moved to trash"
                    }
                    else
                    {
                        ""
                    }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_dev_package_now(&mut self, id: &str)
    {
        match refresh_local_package(&self.game_root(), id)
        {
            Ok(()) =>
            {
                self.status = format!("refreshed the baseline for {id}");
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn verify_experiment_record_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Verify experiment record")
            .add_filter("Experiment record", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match verify_experiment(&game_root, &path)
        {
            Ok(report) if report.matches =>
            {
                self.status = format!(
                    "experiment record matches this environment ({})",
                    report.actual_digest
                );
                self.last_error = None;
            }
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record does not match ({} difference(s))",
                    report.notes.len()
                );
                self.last_error = Some(report.notes.join("; "));
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn inspect_img_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA IMG archive")
            .add_filter("IMG archive", &["img"])
            .pick_file()
        else {
            return;
        };
        match inspect_img_archive(&path, SAMPLE_BROWSE_LIMIT, None)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "IMG {}: {} entries, {} of entry data, {} out-of-bounds",
                    path.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_else(|| path.display().to_string()),
                    info.entries,
                    human_bytes(info.total_entry_bytes),
                    info.out_of_bounds
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn inspect_save_file_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Inspect GTA SA save")
            .add_filter("GTA SA save", &["b"])
            .pick_file()
        else {
            return;
        };
        match inspect_save_file(&path)
        {
            Ok(info) =>
            {
                self.status = format!(
                    "save {}: {}{}{} checksum {}",
                    info.slot
                        .map(|slot| format!("slot {slot}"))
                        .unwrap_or_else(|| "slot ?".to_string()),
                    info.save_name
                        .as_deref()
                        .filter(|name| !name.is_empty())
                        .map(|name| format!(", {name}"))
                        .unwrap_or_default(),
                    info.money
                        .map(|money| format!(", ${money}"))
                        .unwrap_or_default(),
                    info.mission_count
                        .map(|missions| format!(", {missions} mission(s)"))
                        .unwrap_or_default(),
                    if info.checksum_ok { "ok" } else { "mismatch" }
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_completion_gate(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_completion_gate(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "completion gate: {} ok, {} attention, {} blocked, {} manual, {} unknown",
                    report.summary.ok,
                    report.summary.attention,
                    report.summary.blocked,
                    report.summary.manual,
                    report.summary.unknown
                );
                self.completion_gate = Some(report);
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn export_experiment_record(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match export_experiment(&game_root, &profile, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record written to {} (digest {})",
                    report.path, report.record.digest
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_save_sessions(&mut self)
    {
        self.save_panel.sessions = list_sessions(&self.game_root());
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.save_panel.detail = None;
        self.save_panel.diff_from = None;
        self.save_panel.diff_to = None;
        self.save_panel.diff_report = None;
        self.save_panel.sessions_checked = true;
    }

    pub(super) fn request_recover_save_sessions(&mut self)
    {
        let active = self
            .save_panel
            .sessions
            .iter()
            .filter(|session| session.state != "finalized")
            .count();
        if active == 0
        {
            self.status = "no interrupted save session".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Recover interrupted save session".to_string(),
            message: format!(
                "Recover {active} interrupted save session(s)? Progress made in the game is \
                 captured as a recovered revision, then the pre-session live saves are restored."
            ),
            confirm_label: "Recover".to_string(),
            action: ConfirmAction::RecoverSaveSessions,
        });
    }

    pub(super) fn recover_save_sessions_now(&mut self)
    {
        match recover_save_sessions(&self.game_root())
        {
            Ok(reports)=> self.show_sessions_recovered(&reports),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn create_save_set_from_live(&mut self)
    {
        let name = self.inputs.save.new_set.trim().to_string();
        if name.is_empty()
        {
            self.status = "enter a name for the new save set".to_string();
            return;
        }
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match create_save_set(
            &self.game_root(),
            &name,
            None,
            NewSaveSetSource::Live(&sources),
        )
        {
            Ok(created)=> self.show_save_set_created(&created),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn bind_save_set(&mut self, set: &str)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, Some(set))
        {
            Ok(())=> self.show_save_set_bound(&profile, set),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn unbind_save_set(&mut self)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, None)
        {
            Ok(())=> self.show_save_set_unbound(&profile),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn capture_bound_save_set(&mut self)
    {
        let Some(set) = self.selected_profile_save_set() else {
            self.status = "the selected profile does not bind a save set".to_string();
            return;
        };
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match capture_save_set(CaptureRequest {
            game_root: &self.game_root(),
            name: &set,
            roots: &sources,
            reason: "manual capture from the UI",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        })
        {
            Ok(captured)=> self.show_save_set_captured(&set, &captured),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn selected_profile_save_set(&self) -> Option<String>
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .and_then(profile_save_set);
    }

    fn resolve_save_roots_for_ui(
        &self,
        profile: &str,
    ) -> Result<UiSaveRoots, AppError>
    {
        let policy = resolve_save_policy(
            &self.game_root(),
            profile,
            &SavePolicyOverrides::default(),
        );
        let root = policy
            .save_root
            .clone()
            .or_else(|| discover_save_root_for_adapter(policy.adapter, None).ok())
            .ok_or_else(|| {
                AppError::Usage(
                    "no save root resolved; configure the profile's save policy or use the CLI"
                        .to_string(),
                )
            })?;
        let adapter = policy.adapter.map(|adapter| adapter.as_str().to_string());
        return Ok((vec![("saves".to_string(), root)], adapter));
    }

    /// Launch the isolated environment with a managed save session. The
    /// profile's bound set wins; otherwise the first-use default vault is
    /// created from the live saves once and bound, so environment launches are
    /// vaulted by default. Returns false when no save root resolves and there is
    /// no binding, so the caller can fall back to an unmanaged launch.
    /// External changes are confirmed first; cloud paths are refused in the UI
    /// (the CLI has an explicit override).
    pub(super) fn request_managed_environment_launch(
        &mut self,
        ctx: &egui::Context,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed environment launch is already running".to_string();
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                if self.selected_profile_save_set().is_some()
                {
                    self.record_error(err);
                    return true;
                }
                self.status = format!(
                    "no save root to manage ({err}); launching the environment without a \
                     managed save session"
                );
                return false;
            }
        };
        match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Shared =>
            {
                self.status =
                    "launching the environment with the live saves unmanaged".to_string();
                return false;
            }
            LaunchSaveSet::Named(save_set) =>
            {
                if !save_set_exists(&self.game_root(), &save_set)
                {
                    self.record_error(AppError::Usage(format!(
                        "save set `{save_set}` no longer exists"
                    )));
                    return true;
                }
                return self.continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            LaunchSaveSet::Default => {}
        }
        if let Some(save_set) = self.selected_profile_save_set()
        {
            return self.continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        // First use of the default vault: honor it only if it already exists;
        // otherwise ask whether to inherit the live saves once or start empty.
        let vault = default_vault_name(&profile);
        if save_set_exists(&self.game_root(), &vault)
        {
            if let Err(err) =
                set_profile_save_set(&self.game_root(), &profile, Some(&vault))
            {
                self.record_error(err);
                return true;
            }
            return self.continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set: vault,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
        }
        self.pending_vault_choice = Some(PendingVaultChoice {
            profile,
            save_set: vault,
            adapter,
            roots,
            backend: VaultBackend::Environment,
        });
        self.status = "choose how to initialize this profile's save vault".to_string();
        return true;
    }

    /// Launch the profile natively (journaled materialize + run) inside a
    /// managed save session. The Saves picker selects the set; native stays
    /// shared when no set is selected.
    pub(super) fn request_native_managed_launch(
        &mut self,
        ctx: &egui::Context,
        save_set: String,
    ) -> bool
    {
        if self.launch.managed.is_some()
        {
            self.status = "a managed launch is already running".to_string();
            return true;
        }
        if !save_set_exists(&self.game_root(), &save_set)
        {
            self.record_error(AppError::Usage(format!(
                "save set `{save_set}` no longer exists"
            )));
            return true;
        }
        let profile = self.selected_profile.clone();
        let (roots, adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        let variant = self.inputs.variant.trim();
        let variant = if variant.is_empty()
        {
            None
        }
        else
        {
            Some(variant.to_string())
        };
        let native = NativeLaunchSettings {
            activate: self.profile_panel.activate,
            force: self.force_preflight,
            variant,
        };
        return self.queue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile,
                        save_set,
                        adapter,
                        roots,
                        target: ManagedLaunchTarget {
                backend: ManagedBackend::Native,
                native: Some(native),
            },
                    },
                );
    }

    /// Resolve a first-use vault choice and start the managed launch.
    /// `VaultStart::InheritLive` captures the current live saves as revision 1;
    /// otherwise the vault starts empty.
    pub(super) fn resolve_vault_choice(
        &mut self,
        ctx: &egui::Context,
        start: VaultStart,
    )
    {
        let inherit_live = start.inherits_live();
        let Some(choice) = self.pending_vault_choice.take() else {
            return;
        };
        let game_root = self.game_root();
        let created = {
            let sources: Vec<SaveRootSource<'_>> = choice
                .roots
                .iter()
                .map(|(label, path)| SaveRootSource {
                    label: label.as_str(),
                    path: path.as_path(),
                })
                .collect();
            let source = if inherit_live
            {
                NewSaveSetSource::Live(&sources)
            }
            else
            {
                NewSaveSetSource::Empty(&sources)
            };
            create_save_set(
                &game_root,
                &choice.save_set,
                Some("Default vault for environment launches"),
                source,
            )
        };
        if let Err(err) = created
        {
            self.record_error(err);
            return;
        }
        if let Err(err) =
            set_profile_save_set(&game_root, &choice.profile, Some(&choice.save_set))
        {
            self.record_error(err);
            return;
        }
        self.status = format!(
            "created and bound save vault {} ({})",
            choice.save_set,
            if inherit_live { "inherited the live saves" } else { "started empty" }
        );
        match choice.backend
        {
            VaultBackend::Environment =>
            {
                self.continue_managed_launch(
                    ctx,
                    ManagedLaunchPlan {
                        profile: choice.profile,
                        save_set: choice.save_set,
                        adapter: choice.adapter,
                        roots: choice.roots,
                        target: ManagedLaunchTarget {
                            backend: ManagedBackend::Environment,
                            native: None,
                        },
                    },
                );
            }
            VaultBackend::Vfs => self.start_vfs_launch(ctx),
        }
    }

    /// Run preflight for a resolved set and start the environment managed
    /// launch, or queue the external-change confirmation first.
    fn continue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        return self.queue_managed_launch(
            ctx,
            ManagedLaunchPlan {
                target: ManagedLaunchTarget {
                    backend: ManagedBackend::Environment,
                    native: None,
                },
                ..plan
            },
        );
    }

    /// Run preflight for a resolved set and start the managed launch, or queue
    /// the external-change confirmation first.
    fn queue_managed_launch(
        &mut self,
        ctx: &egui::Context,
        plan: ManagedLaunchPlan,
    ) -> bool
    {
        let ManagedLaunchPlan {
            profile,
            save_set,
            adapter,
            roots,
            target,
        } = plan;
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        let preflight = preflight_save_session(SessionPreflight {
        game_root: &self.game_root(),
        save_set: &save_set,
        revision: None,
        roots: &sources,
        profile: Some(&profile),
    });
        drop(sources);
        let preflight = match preflight
        {
            Ok(preflight) => preflight,
            Err(err) =>
            {
                self.record_error(err);
                return true;
            }
        };
        if preflight.cloud_sync && !self.allow_cloud
        {
            self.status = "the save root is cloud-synced; tick \"Allow a cloud-synced save \
                           root for this launch\" or use `environment launch --allow-cloud`."
                .to_string();
            return true;
        }
        let request = ManagedLaunchRequest {
            backend: target.backend,
            native: target.native,
            profile,
            save_set,
            adapter,
            roots,
            accept_external: false,
            allow_cloud: self.allow_cloud,
            external_changes: preflight.external_changes,
            warnings: preflight.warnings,
        };
        if request.external_changes.is_empty()
        {
            self.start_managed_launch(ctx, request);
        }
        else
        {
            self.launch.pending_managed = Some(request);
        }
        return true;
    }

    pub(super) fn start_managed_launch(
        &mut self,
        ctx: &egui::Context,
        request: ManagedLaunchRequest,
    )
    {
        let game_root = self.game_root();
        let profile = request.profile;
        let profile_name = profile.clone();
        let save_set = request.save_set;
        let save_set_label = save_set.clone();
        let adapter = request.adapter;
        let roots = request.roots;
        let accept_external = request.accept_external;
        let allow_cloud = request.allow_cloud;
        let warnings = request.warnings;
        let status_warnings = warnings.clone();
        let backend = request.backend;
        let native = request.native;
        let status_subject = match backend
        {
            ManagedBackend::Environment =>
            {
                format!("the isolated environment for {profile_name}")
            }
            ManagedBackend::Native => format!("{profile_name} natively"),
        };
        let (built, stale) = self
            .environment
            .as_ref()
            .filter(|(name, _)| name == &profile)
            .map(|(_, status)| (status.built, status.stale))
            .unwrap_or((false, false));
        let build_mode = if !built
        {
            Some(false)
        }
        else if stale
        {
            Some(true)
        }
        else
        {
            None
        };
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ManagedLaunchReport, AppError> {
                let sources: Vec<SaveRootSource<'_>> = roots
                    .iter()
                    .map(|(label, path)| SaveRootSource {
                        label: label.as_str(),
                        path: path.as_path(),
                    })
                    .collect();
                match backend
                {
                    ManagedBackend::Environment =>
                    {
                        match build_mode
                        {
                            Some(true) => {
                                rebuild_environment(&game_root, &profile)?;
                            }
                            Some(false) => {
                                build_environment(&game_root, &profile)?;
                            }
                            None => {}
                        }
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "environment",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                let report = launch_environment_with_pid_hook(
                                    &game_root,
                                    &profile,
                                    LaunchWait::Wait,
                                    |pid| {
                                        record_session_game_pid(
                                            &game_root,
                                            session_id,
                                            pid,
                                        )
                                    },
                                )?;
                                record_session_game_exit(
                                    &game_root,
                                    session_id,
                                    report.exit_code.map(i64::from),
                                );
                                Ok(report)
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(ManagedLaunchOutcome::Environment),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                    ManagedBackend::Native =>
                    {
                        let native = native.unwrap_or_default();
                        let outcome = run_managed_save_session(
                            BeginSaveSession {
                                game_root: &game_root,
                                save_set: &save_set,
                                revision: None,
                                profile: &profile,
                                adapter: adapter.as_deref(),
                                backend: "native",
                                roots: &sources,
                                accept_external,
                                allow_cloud,
                            },
                            |session_id| {
                                let (active, mut child) = materialize_and_launch_profile(LaunchProfileRequest {
        game_root: &game_root,
        profile: &profile,
        activate: native.activate,
        variant: native.variant.as_deref(),
        force: native.force,
    })?;
                                let pid = child.id();
                                if let Err(err) =
                                    record_session_game_pid(&game_root, session_id, pid)
                                {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    return Err(err);
                                }
                                let status = child.wait().with_context(|| {
                                    format!("wait for game process {pid}")
                                })?;
                                record_session_game_exit(
                                    &game_root,
                                    session_id,
                                    status.code().map(i64::from),
                                );
                                record_native_run_outcome(&game_root, &active, &status);
                                let cleanup = cleanup_journal_for_game_root(
                                    &game_root,
                                    &active.journal,
                                );
                                drop(active);
                                cleanup?;
                                return Ok((pid, status.code()));
                            },
                        )?;
                        Ok(ManagedLaunchReport {
                            launch: outcome.run.map(|(pid, exit_code)| {
                                ManagedLaunchOutcome::Native {
                                    pid,
                                    exit_code,
                                }
                            }),
                            ended: outcome.ended,
                            warnings,
                        })
                    }
                }
            })();
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.managed = Some(receiver);
        let mut status = format!(
            "launching {status_subject} with managed saves ({save_set_label})…"
        );
        if !status_warnings.is_empty()
        {
            status.push_str(&format!(" warning: {}", status_warnings.join("; ")));
        }
        self.status = status;
    }

    /// Launch the selected profile through the optional VFS provider in a
    /// worker thread; the provider blocks until the game exits.
    pub(super) fn start_vfs_launch(&mut self, ctx: &egui::Context)
    {
        if self.launch.vfs.is_some()
        {
            self.status = "a VFS launch is already running".to_string();
            return;
        }
        let provider = vfs_provider_status();
        if !provider.available
        {
            self.record_error(AppError::Usage(
                provider
                    .reason
                    .unwrap_or_else(|| "the VFS provider is not available".to_string()),
            ));
            return;
        }
        if !provider.mount_supported || !provider.launch_supported
        {
            self.record_error(AppError::Usage(
                "the VFS provider does not report mount and launch capabilities".to_string(),
            ));
            return;
        }
        if !provider.write_isolation_supported && !self.vfs_accept_writes
        {
            self.record_error(AppError::Usage(
                "the VFS provider cannot isolate writes to existing files; acknowledge the \
                 write warning before launching, or use an environment for write isolation"
                    .to_string(),
            ));
            return;
        }
        // First use of the default vault: ask before creating it, matching the
        // environment launch path. A bound set or an existing vault proceeds.
        if self.save_panel.launch == LaunchSaveSet::Default
            && self.selected_profile_save_set().is_none()
            && !save_set_exists(
                &self.game_root(),
                &default_vault_name(&self.selected_profile),
            )
        {
            match self.resolve_save_roots_for_ui(&self.selected_profile)
            {
                Ok((roots, adapter)) =>
                {
                    self.pending_vault_choice = Some(PendingVaultChoice {
                        profile: self.selected_profile.clone(),
                        save_set: default_vault_name(&self.selected_profile),
                        adapter,
                        roots,
                        backend: VaultBackend::Vfs,
                    });
                    self.status =
                        "choose how to initialize this profile's save vault".to_string();
                    return;
                }
                Err(err) =>
                {
                    self.status = format!(
                        "no save root to manage ({err}); launching with the live saves \
                         unmanaged"
                    );
                }
            }
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let launch_profile = profile.clone();
        let (manage_saves, vfs_save_set) = match self.save_panel.launch.clone()
        {
            LaunchSaveSet::Default => (true, None),
            LaunchSaveSet::Shared => (false, None),
            LaunchSaveSet::Named(name) => (true, Some(name)),
        };
        let allow_cloud = self.allow_cloud;
        let (sender, receiver) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = launch_profile_via_vfs(
                &game_root,
                &launch_profile,
                VfsLaunchOptions {
                    accept_live: false,
                    allow_cloud,
                    verify: true,
                    allow_existing_writes: true,
                    manage_saves,
                    save_set: vfs_save_set,
                },
            );
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        self.launch.vfs = Some(receiver);
        self.status = format!("launching {profile} through the VFS provider…");
    }

    pub(super) fn poll_vfs_launch(&mut self)
    {
        let Some(receiver) = self.launch.vfs.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report)) =>
            {
                let mut status = format!(
                    "VFS launch exited (pid {}, exit {}) with {} directory mount(s)",
                    report.pid, report.exit_code, report.directory_mounts
                );
                if !report.write_isolation_supported
                {
                    status.push_str(
                        "; write isolation is not supported, so existing-file writes are \
                         not protected",
                    );
                }
                if !report.drift.is_empty()
                {
                    status.push_str(&format!(
                        "; {} library source(s) drifted",
                        report.drift.len()
                    ));
                }
                self.status = status.clone();
                self.last_error = if report.drift.is_empty()
                {
                    None
                }
                else
                {
                    Some(format!("VFS drift detected: {}", report.drift.join("; ")))
                };
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.vfs = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the VFS launch ended unexpectedly".to_string(),
                ));
            }
        }
    }

    pub(super) fn poll_managed_launch(&mut self)
    {
        let Some(receiver) = self.launch.managed.take() else {
            return;
        };
        match receiver.try_recv()
        {
            Ok(Ok(report)) =>
            {
                let mut status = match &report.launch
                {
                    Ok(ManagedLaunchOutcome::Environment(launch)) => {
                        format!("isolated environment exited (pid {})", launch.pid)
                    }
                    Ok(ManagedLaunchOutcome::Native { pid, exit_code }) => format!(
                        "native run exited (pid {pid}{})",
                        exit_code
                            .map(|code| format!(", exit {code}"))
                            .unwrap_or_default()
                    ),
                    Err(err) => format!("managed launch failed: {err}"),
                };
                match &report.ended
                {
                    Ok(ended) =>
                    {
                        status.push_str(&format!(
                            "; save set {} captured {}{}{}",
                            ended.save_set,
                            ended.captured_revision,
                            if ended.live_restored
                            {
                                " and the previous live saves were restored"
                            }
                            else
                            {
                                ""
                            },
                            ended
                                .save_diff
                                .as_ref()
                                .map(|diff| format!(
                                    " ({} added, {} changed, {} removed save file(s){})",
                                    diff.added,
                                    diff.changed,
                                    diff.removed,
                                    match (&diff.from_save, &diff.to_save) {
                                        (Some(before), Some(after)) =>
                                            format!(
                                                "; money {} → {}, missions {} → {}",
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
                                            ),
                                        _ => String::new(),
                                    }
                                ))
                                .unwrap_or_default()
                        ));
                    }
                    Err(err) =>
                    {
                        status.push_str(&format!(
                            "; the save session could not be finalized: {err}"
                        ));
                    }
                }
                for warning in &report.warnings
                {
                    status.push_str(&format!("; warning: {warning}"));
                }
                let failed = report.launch.is_err() || report.ended.is_err();
                self.launch.last_outcome = Some(status.clone());
                if failed
                {
                    self.record_error(AppError::Tool(status));
                }
                else
                {
                    self.status = status;
                    self.last_error = None;
                }
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
                self.refresh_environment();
            }
            Ok(Err(err)) => self.record_error(err),
            Err(std::sync::mpsc::TryRecvError::Empty) =>
            {
                self.launch.managed = Some(receiver);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) =>
            {
                self.record_error(AppError::Tool(
                    "the managed environment launch ended unexpectedly".to_string(),
                ));
            }
        }
    }

    /// Read the selected profile's copy-on-write environment status. The
    /// manifest can be large, so this is cached and refreshed on tab entry.
    pub(super) fn refresh_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        match environment_status(&self.game_root(), &profile)
        {
            Ok(status) => self.environment = Some((profile, status)),
            Err(err) =>
            {
                self.environment = None;
                self.last_error = Some(err.to_string());
            }
        }
    }

    pub(super) fn build_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        // Decide from the environment on disk, not from the cached status for
        // whichever profile was selected when the panel last loaded. A profile
        // switched to after its environment exists must rebuild, not call the
        // "build" path that refuses an existing deployment.
        let built = environment_status(&game_root, &profile)
            .map(|status| status.built)
            .unwrap_or(false);
        let label = if built
        {
            "rebuilding environment"
        }
        else
        {
            "building environment"
        };
        self.summaries.environment_verify = None;
        let progress = std::sync::Arc::new(std::sync::Mutex::new(
            None::<CowBuildProgress>,
        ));
        self.environment_progress = Some(progress.clone());
        let worker_progress = progress.clone();
        let repaint = ctx.clone();
        self.spawn_task(ctx, label, move || {
            let callback = |update: CowBuildProgress| {
                if let Ok(mut slot) = worker_progress.lock()
                {
                    *slot = Some(update);
                }
                repaint.request_repaint();
            };
            let callback_ref: &dyn Fn(CowBuildProgress) = &callback;
            let result = if built
            {
                rebuild_environment_with_progress(&game_root, &profile, Some(callback_ref))
            }
            else
            {
                build_environment_with_progress(&game_root, &profile, Some(callback_ref))
            };
            TaskResult::EnvironmentBuilt(result)
        });
    }

    pub(super) fn apply_environment_built(
        &mut self,
        result: Result<CowBuildReport, AppError>,
    )
    {
        self.environment_progress = None;
        match result
        {
            Ok(report) =>
            {
                self.status = format!(
                    "environment {}: {} base files ({} linked, {} copied), {} overlay files, {}",
                    report.profile,
                    report.stats.base.files,
                    report.stats.base.linked,
                    report.stats.base.copied,
                    report.stats.overlay_files,
                    human_bytes(report.stats.copied_bytes)
                );
                self.last_error = None;
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn verify_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        self.spawn_task(ctx, "verifying environment", move || {
            let verify_environment_value = verify_environment(&game_root, &profile);
            TaskResult::EnvironmentVerified(verify_environment_value)
        });
    }

    pub(super) fn apply_environment_verified(
        &mut self,
        result: Result<CowVerifyReport, AppError>,
    )
    {
        match result
        {
            Ok(report) =>
            {
                let summary = if report.ok
                {
                    "verified: every environment file matches the manifest".to_string()
                }
                else
                {
                    format!(
                        "verify failed: {} missing, {} changed",
                        report.missing.len(),
                        report.changed.len()
                    )
                };
                self.status = summary.clone();
                self.summaries.environment_verify = Some(summary);
                self.last_error = if report.ok
                {
                    None
                }
                else
                {
                    Some("the environment does not match its manifest; rebuild it".to_string())
                };
            }
            Err(err) => self.record_error(err),
        }
    }

    /// How the selected profile is launched: the journaled native run (the
    /// default) or its isolated copy-on-write environment.
    pub(super) fn deployment_mode(&self) -> DeploymentMode
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .map(profile_deployment)
            .unwrap_or(DeploymentMode::Native);
    }

    pub(super) fn set_deployment_mode(&mut self, mode: DeploymentMode)
    {
        let game_root = self.game_root();
        let profile_name = self.selected_profile.clone();
        match set_profile_deployment(&game_root, &profile_name, mode)
        {
            Ok(()) =>
            {
                self.status = format!(
                    "{profile_name}: deployment mode {}",
                    mode.as_key()
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn apply_environment_launched(
        &mut self,
        result: Result<CowLaunchReport, AppError>,
    )
    {
        match result
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "launched isolated environment for {} (pid {})",
                    report.profile, report.pid
                );
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn launch_environment_now(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match launch_environment(&game_root, &profile, LaunchWait::Detach)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status =
                    format!("launched isolated environment (pid {})", report.pid);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Import this game's Vortex downloads in the background. The game bucket
    /// is mapped from the adapter; archives stay in Vortex's downloads folder.
    pub(super) fn import_vortex_downloads_now(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "importing Vortex downloads", move || {
            let import_vortex_downloads_value = import_vortex_downloads(
                &game_root,
                &VortexImportOptions::default(),
            );
            TaskResult::VortexImported(import_vortex_downloads_value)
        });
    }

    /// Re-derive the whole library's local names/descriptions/thumbnails, then
    /// enrich confirmed hosted sources. Runs off the UI thread.
    pub(super) fn refresh_all_display_metadata(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "refreshing mod names and thumbnails", move || {
            if let Err(err) = backfill_display_metadata(&game_root)
            {
                return TaskResult::DisplayRefreshed(Err(err));
            }
            let refresh_display_metadata_value_2 = refresh_display_metadata(
                &game_root,
                None,
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: true,
                    force: false,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value_2)
        });
    }

    /// Refresh one mod's local + hosted presentation metadata off the UI thread.
    /// Network failures are reported in the task result, never by blocking.
    pub(super) fn refresh_mod_metadata(&mut self, ctx: &egui::Context, mod_id: &str)
    {
        let game_root = self.game_root();
        let ids = vec![mod_id.to_string()];
        self.spawn_task(ctx, "refreshing mod metadata", move || {
            let refresh_display_metadata_value = refresh_display_metadata(
                &game_root,
                Some(&ids),
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: false,
                    force: true,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value)
        });
    }

    pub(super) fn request_delete_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        let built = self
            .environment
            .as_ref()
            .map(|(name, status)| name == &profile && status.built)
            .unwrap_or(false);
        if !built
        {
            self.status = "no environment to delete".to_string();
            return;
        }
        self.request_confirm(PendingConfirm {
            title: "Delete isolated environment".to_string(),
            message: format!(
                "Move the copy-on-write environment for `{profile}` to the manager trash? \
                 The base install is untouched, and the environment can be rebuilt."
            ),
            confirm_label: "Delete".to_string(),
            action: ConfirmAction::DeleteEnvironment(profile),
        });
    }

    pub(super) fn delete_environment_now(&mut self, profile: &str)
    {
        match delete_environment(&self.game_root(), profile)
        {
            Ok(true) =>
            {
                self.status = format!("environment for {profile} moved to trash");
                self.refresh_environment();
            }
            Ok(false) => self.status = format!("no environment for {profile}"),
            Err(err) => self.record_error(err),
        }
    }

    /// Prune captured versions and old update records into restorable trash.
    pub(super) fn prune_updates(&mut self, dry_run: bool)
    {
        match prune_update_state(
            &self.game_root(),
            self.update.keep_versions,
            PRUNE_RECORD_LIMIT,
            DryRun::from_dry_run(dry_run),
        )
        {
            Ok(report) =>
            {
                self.status = format!(
                    "update prune{}: {} version(s), {} plan(s), {} batch(es), {}",
                    if dry_run { " (dry run)" } else { "" },
                    report.removed.versions,
                    report.removed.plans,
                    report.removed.batches,
                    human_bytes(report.bytes_freed)
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn rollback_mod_now(&mut self, mod_id: &str, key: &str)
    {
        let game_root = self.game_root();
        let _lock = match acquire_run_lock(&game_root)
        {
            Ok(lock) => lock,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        match restore_mod_version(&game_root, mod_id, key)
        {
            Ok(report) =>
            {
                let mut status = format!(
                    "rolled back {} to {}",
                    report.mod_id, report.restored_key
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
                if let Some(details) = self.mod_info.as_mut()
                    && details.id == mod_id
                {
                    details.versions = list_mod_versions(&game_root, mod_id).ok();
                }
                // A built environment for the active profile would still hold
                // the old files; rebuild it so the next launch is correct.
                if let Some(note) = rollback_environment_note(&game_root, mod_id)
                {
                    status.push_str(&note);
                }
                self.last_error = None;
                self.status = status;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn restore_trash_batch(&mut self, batch_name: &str)
    {
        let game_root = self.game_root();
        let force = self.force_trash_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_trash(&game_root, batch_name, ForceMode::from_force(force)));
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
        self.save_panel.policy = Some(policy.clone());
        self.save_panel.snapshots = list_save_snapshots(&policy.backup_dir);
        self.inputs.save.mode = policy.mode.label().to_string();
        self.inputs.save.root_input = policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.inputs.save.backup_dir_input = policy.backup_dir.display().to_string();
        self.inputs.save.retention_input = policy.retention.to_string();
        self.save_panel.files = saves;
        self.save_panel.provenance = save_history(&game_root);
    }

    pub(super) fn save_profile_save_policy_from_ui(&mut self)
    {
        let mode = match SaveBackupMode::from_name(&self.inputs.save.mode)
        {
            Some(mode) => mode,
            None => {
                self.status = "save mode must be off, snapshot, or prompt".to_string();
                return;
            }
        };
        let retention = if self.inputs.save.retention_input.trim().is_empty()
        {
            None
        }
        else
        {
            match self.inputs.save.retention_input.trim().parse::<usize>()
            {
                Ok(value) => Some(value),
                Err(_) => {
                    self.status = "retention must be a positive integer".to_string();
                    return;
                }
            }
        };
        let root = self.inputs.save.root_input.trim();
        let backup = self.inputs.save.backup_dir_input.trim();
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
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.save_panel.force_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_save_snapshot(&game_root, &policy, snapshot, ForceMode::from_force(force)));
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
        let name = self.inputs.profiles.adopt.trim().to_string();
        let name = if name.is_empty() {
            format!("adopted-{}", unix_now())
        } else {
            name
        };
        let activate = self.inputs.adopt_activate;
        let merge = self.inputs.adopt_merge;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| apply_adopt(
                &game_root,
                &name,
                if activate
                {
                    Activation::Activate
                }
                else
                {
                    Activation::LeaveInactive
                },
                if merge
                {
                    ProfileMerge::Merge
                }
                else
                {
                    ProfileMerge::RefuseExisting
                },
            ));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.inputs.profiles.adopt = result.profile.clone();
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
        let Some(policy) = self.save_panel.policy.clone() else {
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
        let target = self.inputs.preset.target.trim().to_string();
        let plan_path = self.inputs.preset.plan.trim().to_string();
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

    fn steam_intercept_request(&self) -> Result<(PathBuf, PathBuf), AppError>
    {
        let manager = std::env::current_exe()?;
        let shim = manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"));
        return Ok((manager, shim));
    }

    pub(super) fn set_allow_cloud_saves(&mut self, allow: bool)
    {
        match update_user_config(serde_json::json!({"allow_cloud_saves": allow}))
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!(
                    "cloud-synced save roots are {} for managed launches",
                    if allow { "allowed" } else { "blocked" }
                );
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn refresh_state_backups(&mut self)
    {
        let game_root = self.game_root();
        match list_state_backups(StateBackupTarget::Game(&game_root))
        {
            Ok(backups) =>
            {
                self.last_error = None;
                if self.state_backup_selected.is_empty()
                    && let Some(first) = backups.first()
                {
                    self.state_backup_selected = first.id.clone();
                }
                self.state_backups = backups;
                self.state_backups_checked = true;
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn create_state_backup_now(&mut self)
    {
        let game_root = self.game_root();
        match create_state_backup(StateBackupTarget::Game(&game_root), "ui", "manual")
        {
            Ok(entry) =>
            {
                self.last_error = None;
                self.state_backup_selected = entry.id.clone();
                self.status = format!("state backup {} created ({} files)", entry.id, entry.files);
                self.refresh_state_backups();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn verify_state_backup_selected(&mut self)
    {
        let id = self.state_backup_selected.clone();
        if id.is_empty()
        {
            self.status = "select a state backup first".to_string();
            return;
        }
        let game_root = self.game_root();
        match verify_state_backup(StateBackupTarget::Game(&game_root), &id)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = if report.ok
                {
                    format!("state backup {id}: ok")
                }
                else
                {
                    format!(
                        "state backup {id}: {} missing, {} corrupt",
                        report.missing.len(),
                        report.corrupt.len()
                    )
                };
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_restore_state_backup(&mut self, id: &str)
    {
        self.pending_confirm = Some(PendingConfirm {
            title: "Restore manager state".to_string(),
            message: format!(
                "Replace profiles, mod configs and metadata with state backup {id}? \
                 A pre-restore backup is taken first; game files and the mod library are \
                 not changed by this restore."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreStateBackup(id.to_string()),
        });
    }

    pub(super) fn restore_state_backup_now(&mut self, id: &str)
    {
        let game_root = self.game_root();
        match restore_state_backup(StateBackupTarget::Game(&game_root), id)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "restored state backup {} ({} files; pre-restore {})",
                    id, report.restored, report.pre_restore
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
                self.refresh_state_backups();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn prune_state_backups_now(&mut self)
    {
        let game_root = self.game_root();
        match prune_state_backups(
            StateBackupTarget::Game(&game_root),
            crate::settings::state_backup_keep(),
        )
        {
            Ok(moved) =>
            {
                self.last_error = None;
                self.status = format!("pruned {moved} state backup(s)");
                self.refresh_state_backups();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn install_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match self.steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match install_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt installed for {} supported app(s); {} changed{}",
                    report.targets.len(),
                    report.changed,
                    report
                        .backup
                        .as_deref()
                        .map(|backup| format!("; backup {backup}"))
                        .unwrap_or_default()
                ));
                self.status =
                    "Steam launch prompt installed for all supported Steam games".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn remove_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match self.steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: false,
        };
        match remove_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "Steam prompt removed for {} supported app(s); {} restored",
                    report.targets.len(),
                    report.changed
                ));
                self.status = "Steam launch prompt removed".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn check_steam_launch_prompt(&mut self)
    {
        let (manager, shim) = match self.steam_intercept_request()
        {
            Ok(paths) => paths,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let request = SteamInterceptRequest {
            game_roots: &[],
            shim: &shim,
            manager: &manager,
            account: None,
            steam_root: None,
            localconfig: None,
            replace: false,
            dry_run: true,
        };
        match status_steam_intercept(&request)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.summaries.steam_intercept = Some(format!(
                    "{} supported app(s); Steam {}; {} already wrapped",
                    report.targets.len(),
                    if report.steam_running { "is running" } else { "is closed" },
                    report
                        .targets
                        .iter()
                        .filter(|target| target.current.contains("sa-mod-manager-shim"))
                        .count()
                ));
            }
            Err(err) => self.record_error(err),
        }
    }

}
