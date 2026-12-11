/// A clashing package name is first suffixed with two; diff and candidate
/// lists are capped for display.
const FIRST_SUFFIX: usize = 2;
const PATH_LIST_LIMIT: usize = 10;
const CANDIDATE_LIST_LIMIT: usize = 12;
use crate::workspace::ProfileRootEnabledState;
pub(super) struct ProfileRootToggle<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) state: ProfileRootEnabledState,
}

pub(super) struct ProfileRootTargetEdit<'a>
{
    pub(super) mod_id: &'a str,
    pub(super) source: &'a str,
    pub(super) target: &'a str,
}

impl SanAndreasModUi
{
    pub(super) fn refresh_pending_runs(&mut self)
    {
        self.pending_runs = load_pending_run_records(&self.game_root()).unwrap_or_default();
        if self.pending_journal.is_none()
        {
            self.pending_journal = self
                .pending_runs
                .first()
                .map(|record| record.journal.clone());
        }
        if !self.pending_runs.is_empty() && !self.recovery_focus_applied
        {
            self.tab = crate::ui::state::UiTab::Run;
            self.recovery_focus_applied = true;
        }
    }

    pub(super) fn tick_pending_run_watcher(&mut self)
    {
        self.poll_game_child();
        if self.last_pending_watch.elapsed() < crate::settings::pending_run_watch_interval()
        {
            return;
        }
        self.last_pending_watch = Instant::now();
        self.cleanup_finished_pending_runs();
    }

    pub(super) fn poll_game_child(&mut self)
    {
        let Some(child) = &mut self.game_child else {
            return;
        };
        match child.try_wait()
        {
            Ok(Some(status)) => self.handle_game_exit(status),
            Ok(None) => {}
            Err(err) => {
                self.game_child = None;
                self.active_run = None;
                self.status = format!("could not check game process: {err}");
            }
        }
    }
    fn handle_game_exit(&mut self, status: ExitStatus)
    {
        let journal = self.pending_journal.to_owned();
        self.game_child = None;
        self.record_run_exit_outcome(status);
        if let Some(journal) = journal
        {
            match self.cleanup_journal(&journal)
            {
                Ok(())=> self.record_cleanup_after_exit(),
                Err(err) => {
                    self.refresh_pending_runs();
                    self.status = format!("game exited; automatic cleanup failed: {err}");
                }
            }
        }
        else
        {
            self.cleanup_finished_pending_runs();
        }
    }
    /// Persist the full outcome (result, exit code, duration, launch args) of the
    /// run this session launched, once its game process has exited. Only possible
    /// while we still hold the `ActiveRun` context; a no-op otherwise.
    fn record_run_exit_outcome(&mut self, status: ExitStatus)
    {
        let Some(active) = self.active_run.as_ref() else {
            return;
        };
        let finished_unix = unix_now();
        let (result, exit_code) = if status.success() {
            (RUN_RESULT_SUCCESS, status.code())
        } else {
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
        if let Err(err) = write_run_outcome(&state_directory(&self.game_root()), &outcome)
        {
            log_warn!("could not record run outcome: {err}");
        }
    }

    /// Every UI cleanup goes through here (game exit, the watcher, Clean). If
    /// this session launched a run it already holds the run lock; otherwise the
    /// lock is taken, so a cleanup never rolls back under another process's run.
    /// Cleaning the session's own run ends it and releases its lock, whichever
    /// path finally succeeded.
    fn cleanup_journal(&mut self, journal: &Path) -> Result<(), AppError>
    {
        let game_root = self.game_root();
        let _run_lock = if self.active_run.is_some() {
            None
        } else {
            Some(acquire_run_lock(&game_root)?)
        };
        cleanup_journal_for_game_root(&game_root, journal)?;
        let own_run = self.pending_journal.as_deref() == Some(journal)
            || self
                .active_run
                .as_ref()
                .is_some_and(|active| active.journal == journal);
        if own_run
        {
            self.pending_journal = None;
            self.active_run = None;
        }
        return Ok(());
    }

    fn selected_pending_run(&self) -> Option<PendingRunRecord>
    {
        if let Some(journal) = &self.pending_journal
        {
            if let Some(record) = self
                .pending_runs
                .iter()
                .find(|record| &record.journal == journal)
            {
                return Some(record.clone());
            }
            return Some(PendingRunRecord {
                journal: journal.clone(),
                pid: None,
                status: PendingRunStatus::Unknown,
                detail: "selected cleanup record is not tracked".to_string(),
            });
        }
        return self.pending_runs.first().cloned();
    }

    fn is_pending_run_running(&mut self, record: &PendingRunRecord) -> bool
    {
        self.poll_game_child();
        if self.game_child.is_some()
        {
            return true;
        }
        return record.status == PendingRunStatus::Running
            || record.pid.map(is_child_program_running).unwrap_or(false);
    }

    fn has_unsafe_pending_runs_for_launch(&self) -> bool
    {
        return self.pending_runs
            .iter()
            .any(|record| !self.is_pending_run_current_session_running(record));
    }

    fn is_pending_run_current_session_running(&self, record: &PendingRunRecord) -> bool
    {
        return is_pending_run_match_for_current_session(
            record,
            self.game_child.as_ref().map(|child| child.id()),
        );
    }

    pub(super) fn pending_cleanup_summary(&self) -> Option<String>
    {
        if self.pending_runs.is_empty()
        {
            return None;
        }
        let stale = self.count_pending_status(PendingRunStatus::Stale);
        let running = self.count_pending_status(PendingRunStatus::Running);
        let unknown = self.count_pending_status(PendingRunStatus::Unknown);
        let invalid = self.count_pending_status(PendingRunStatus::Invalid);
        return Some(format!(
            "{} temporary runs need cleanup: {stale} finished, {running} running, {unknown} unknown, {invalid} invalid",
            self.pending_runs.len()
        ));
    }

    fn count_pending_status(&self, status: PendingRunStatus) -> usize
    {
        return self.pending_runs
            .iter()
            .filter(|record| record.status == status)
            .count();
    }

    fn cleanup_finished_pending_runs(&mut self)
    {
        self.refresh_pending_runs();
        let stale_runs = self
            .pending_runs
            .iter()
            .filter(|record| record.status == PendingRunStatus::Stale)
            .cloned()
            .collect::<Vec<_>>();
        if stale_runs.is_empty()
        {
            return;
        }

        let mut cleaned = 0;
        let mut first_error = None;
        for record in stale_runs
        {
            match self.cleanup_journal(&record.journal)
            {
                Ok(()) => cleaned += 1,
                Err(err) => {
                    first_error = Some(err);
                    break;
                }
            }
        }
        self.refresh_pending_runs();
        self.status = match first_error {
            Some(err) => format!("auto-cleaned {cleaned} finished runs; then failed: {err}"),
            None => format!("auto-cleaned {cleaned} finished runs"),
        };
    }
}

impl SanAndreasModUi
{
    pub(super) fn create_profile(&mut self)
    {
        let name = self.inputs.profiles.new.trim().to_string();
        if name.is_empty()
        {
            self.status = "profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&name);
        let profile_name = result.name;
        let note = result.note;
        self.run_action("created profile", |game_root| {
            create_profile(game_root, &profile_name)
        });
        // Only follow the picker to the new profile when it was actually created.
        if self.last_error.is_none()
        {
            self.select_profile_after_action(profile_name);
        }
        self.inputs.profiles.new.clear();
        self.note_name_normalization(note);
    }

    pub(super) fn set_active_selected_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("set active profile", |game_root| {
            set_active_profile(game_root, &profile)
        });
    }

    pub(super) fn save_profile_display(&mut self)
    {
        let profile = self.selected_profile.clone();
        let title = self.profile_panel.title_edit.clone();
        let description = self.profile_panel.description_edit.clone();
        match set_profile_display(
            &self.game_root(),
            &profile,
            Some(title.as_str()),
            Some(description.as_str()),
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated profile title for {profile}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn copy_selected_profile(&mut self)
    {
        if self.inputs.profiles.copy.trim().is_empty()
        {
            self.status = "destination profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.copy);
        let dest = result.name;
        let note = result.note;
        let source = self.selected_profile.to_owned();
        let target = dest.clone();
        self.run_action("copied profile", |game_root| {
            copy_profile(game_root, ProfileCopyRequest { source_name: &source, dest_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(dest);
        }
        self.inputs.profiles.copy.clear();
        self.note_name_normalization(note);
    }

    /// Export the selected profile plus its mod configs as a portable JSON
    /// bundle (the CLI's `profile-export`).
    pub(super) fn export_profile_bundle_from_ui(&mut self)
    {
        let profile = self.selected_profile.clone();
        let Some(path) = rfd::FileDialog::new()
            .set_title("Export profile bundle")
            .set_file_name(format!("{profile}.samm-profile.json"))
            .add_filter("Profile bundle", &["json"])
            .save_file()
        else {
            return;
        };
        let game_root = self.game_root();
        match export_profile_bundle(&game_root, &profile, Some(&path))
        {
            Ok(export) => {
                self.last_error = None;
                self.status = format!("exported {} mod(s) to {}", export.mods, export.path);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Import a portable profile bundle, refusing to overwrite an existing
    /// profile (the CLI's `profile-import` without `--force`).
    pub(super) fn import_profile_bundle_from_ui(&mut self)
    {
        let Some(path) = rfd::FileDialog::new()
            .set_title("Import profile bundle")
            .add_filter("Profile bundle", &["json"])
            .pick_file()
        else {
            return;
        };
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| import_profile_bundle(BundleImportRequest {
        game_root: &game_root,
        bundle_path: &path,
        name_override: None,
        force: false,
        activate: false,
    }));
        match result
        {
            Ok(import)=> self.show_bundle_import(import),
            Err(err) => self.record_error(err),
        }
    }

    /// Release the run context once the exit cleanup has succeeded.
    fn record_cleanup_after_exit(&mut self)
    {
            self.pending_journal = None;
            // Cleanup is done; release the session-long run lock.
            self.active_run = None;
            self.refresh_pending_runs();
            self.status = "game exited; cleaned temporary files".to_string();
        
    }

    /// Show what a portable profile import brought in and what needs attention.
    fn show_bundle_import(&mut self, import: ProfileBundleImport)
    {
        self.last_error = None;
        let missing = if import.missing_library.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} mod source(s) missing, re-import those packages",
                import.missing_library.len()
            )
        };
        let mismatched = if import.content_mismatches.is_empty()
        {
            String::new()
        }
        else
        {
            format!(
                "; {} source(s) differ from the bundle's recorded identity",
                import.content_mismatches.len()
            )
        };
        self.status = format!(
            "imported profile {} ({} mod config(s), {} kept){}{}",
            import.profile,
            import.imported_mods,
            import.kept_existing,
            missing,
            mismatched
        );
        self.selected_profile = import.profile;
        self.refresh();
    
    }

    /// Show the removed mod and refresh the library and trash views.
    fn show_mod_removal(&mut self, removal: ModRemoval)
    {
        self.last_error = None;
        self.status = format!(
            "removed {}{}",
            removal.id,
            if removal.trash_batches.is_empty() {
                String::new()
            } else {
                " (restorable from trash)".to_string()
            }
        );
        self.refresh();
        self.refresh_trash();
    
    }

    /// Record the new per-file winner and refresh the list.
    fn show_winner_set(&mut self, profile: &str, pattern: &str, winner: &str)
    {
        self.inputs.winner_pattern.clear();
        self.inputs.winner_mod.clear();
        self.last_error = None;
        self.status = format!("{profile}: winner {pattern} = {winner}");
        self.refresh();
    
    }

    /// Show the kept setting patch and refresh the editor.
    fn show_patch_kept(&mut self, profile: &str, target: &str, key: &str, section: Option<&str>)
    {
        self.last_error = None;
        let scope = section
            .map(|section| format!("[{section}] {key}"))
            .unwrap_or_else(|| key.to_string());
        self.status = format!("{profile}: kept `{scope}` in {target}");
        self.refresh();
    
    }

    /// Show a created profile and select it.
    fn show_profile_created(&mut self, name: String, variant_id: &str)
    {
        self.last_error = None;
        self.status = format!("created profile {name} bound to variant {variant_id}");
        self.inputs.profiles.new.clear();
        self.inputs.variant = variant_id.to_string();
        self.selected_profile = name;
        self.refresh();
    
    }

    /// Show that a per-file winner was cleared.
    fn show_winner_cleared(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: winner cleared for {pattern}");
        self.refresh();
    
    }

    /// Show a newly ignored pattern and refresh the list.
    fn show_ignore_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.ignore_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: ignore {pattern}");
        self.refresh();
    
    }

    /// Show that an ignore pattern was removed.
    fn show_ignore_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer ignore {pattern}");
        self.refresh();
    
    }

    /// Show a newly skipped pattern and refresh the list.
    fn show_skip_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.skip_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: skip {pattern}");
        self.refresh();
    
    }

    /// Show that a skip pattern was removed.
    fn show_skip_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer skip {pattern}");
        self.refresh();
    
    }

    pub(super) fn rename_selected_profile(&mut self)
    {        if self.inputs.profiles.rename.trim().is_empty()
        {
            self.status = "new profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.rename);
        let new_name = result.name;
        let note = result.note;
        let old = self.selected_profile.to_owned();
        let target = new_name.clone();
        self.run_action("renamed profile", |game_root| {
            rename_profile(game_root, ProfileRenameRequest { old_name: &old, new_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(new_name);
        }
        self.inputs.profiles.rename.clear();
        self.note_name_normalization(note);
    }

    pub(super) fn set_all_selected_profile_mods(&mut self, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let label = activation.label();
        self.run_action(&format!("{label} all mods"), |game_root| {
            set_all_profile_mods(game_root, &profile, activation)
        });
    }

    pub(super) fn request_delete_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.request_confirm(PendingConfirm { title: "Delete profile".to_string(), message: format!("Delete profile `{profile}`? This is not undoable."), confirm_label: "Delete".to_string(), action: ConfirmAction::DeleteProfile(profile) });
    }

    pub(super) fn delete_selected_profile(&mut self, name: &str)
    {
        let name = name.to_string();
        self.run_action("deleted profile", |game_root| {
            delete_profile(game_root, &name)
        });
        // Fall back to `default` only if the delete actually happened.
        if self.last_error.is_none()
        {
            self.select_profile_after_action("default".to_string());
        }
    }

    pub(super) fn save_launch_args(&mut self)
    {
        // Space-separated tokens become launch arguments, matching `profile-args`.
        let args: Vec<String> = self
            .inputs.launch_args
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launch args", |game_root| {
            set_profile_launch_args(game_root, &profile, args)
        });
    }

    pub(super) fn save_launch_executable(&mut self)
    {
        let value = self.inputs.launch_executable.trim().to_string();
        let launcher = if value.is_empty() { None } else { Some(value) };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launcher", |game_root| {
            set_profile_launch_executable(game_root, &profile, launcher)
        });
    }

    /// Bind the selected profile to a launch variant (blank clears it). An
    /// explicit `--variant` at launch still wins over this.
    pub(super) fn save_profile_variant(&mut self)
    {
        let value = self.inputs.profiles.variant.trim().to_string();
        let variant = if value.is_empty() {
            None
        } else {
            Some(value)
        };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved profile variant", |game_root| {
            set_profile_variant(game_root, &profile, variant)
        });
    }

    /// Declare whether the selected profile is for online or single-player play.
    pub(super) fn acknowledge_online_risk_from_ui(&mut self, acknowledged: bool)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_online_risk_acknowledged(
            &game_root,
            &profile,
            if acknowledged
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status = if acknowledged
                {
                    "acknowledged online play with this profile's mods".to_string()
                }
                else
                {
                    "online risk acknowledgement cleared".to_string()
                };
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn set_profile_online_policy_from_ui(&mut self, policy: OnlinePolicy)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("saved online policy", |game_root| {
            set_profile_online_policy(game_root, &profile, policy)
        });
    }

    pub(super) fn set_profile_root_enabled(&mut self, toggle: ProfileRootToggle<'_>)
    {
        let mod_id = toggle.mod_id;
        let source = toggle.source;
        let state = toggle.state;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        self.run_action("updated root override", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_override(game_root, selector, state)
        });
    }

    pub(super) fn save_profile_root_target(&mut self, edit: ProfileRootTargetEdit<'_>)
    {
        let mod_id = edit.mod_id;
        let source = edit.source;
        let target = edit.target;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        let target = target.to_string();
        self.run_action("retargeted install root", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_target(game_root, selector, &target)
        });
    }

    /// Surface a profile-name normalization note in the status bar, but only on a
    /// successful action so it never masks an error banner.
    fn note_name_normalization(&mut self, note: Option<String>)
    {
        if let (Some(note), None) = (note, &self.last_error)
        {
            self.status = format!("{}; {note}", self.status);
        }
    }
}

impl SanAndreasModUi
{
    pub(super) fn import_package(&mut self, ctx: &egui::Context)
    {
        let trimmed_package = self.inputs.import_path.trim();
        let package = PathBuf::from(trimmed_package);
        if package.as_os_str().is_empty()
        {
            self.status = "package path is required".to_string();
            return;
        }
        let profile = self.selected_profile.to_owned();
        let game_root = self.game_root();
        let include_all_options = self.inputs.include_all_options;
        // Process-local password for encrypted archives; never persisted.
        if self.inputs.archive_password.is_empty()
        {
            clear_archive_password();
        }
        else
        {
            set_archive_password(self.inputs.archive_password.clone());
        }
        // Extraction + copy into the library can be slow; run it off the UI thread.
        self.spawn_task(ctx, "importing package", move || {
            let options = CommandOptions {
                game_root: game_root.clone(),
                profile,
                includes: BTreeSet::new(),
                excludes: BTreeSet::new(),
                write_manifest: false,
            };
            // Serialize with runs/cleanup so an import cannot race a materialize.
            let import_result = acquire_run_lock(&game_root)
                .and_then(|_lock| {
                    import_package_with_options(
                        &package,
                        &options,
                        if include_all_options
                        {
                            OptionSelection::IncludeAll
                        }
                        else
                        {
                            OptionSelection::DeclaredOnly
                        },
                        RootRefresh::Keep,
                    )
                });
            TaskResult::Import(import_result)
        });
    }
}

impl SanAndreasModUi
{
    /// Write a mod's library contents and install roots into a `.wrap` package
    /// that re-analyzes with the same layout (the CLI's `wrap export`).
    pub(super) fn export_mod_wrap(&mut self, mod_id: &str)
    {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export mod as .wrap package")
            .set_file_name(format!("{}.wrap", safe_name(mod_id)))
            .add_filter("wrap package", &["wrap", "zip"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none()
        {
            path.set_extension("wrap");
        }
        let game_root = self.game_root();
        match export_wrap(&game_root, mod_id, Some(&path))
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported wrap package {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_remove_library_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Remove from manager".to_string(),
            message: format!(
                "Remove `{mod_id}` from the manager library and every profile? Its folders move to trash and can be restored."
            ),
            confirm_label: "Remove".to_string(),
            action: ConfirmAction::RemoveLibraryMod(mod_id.to_string()),
        });
    }

    pub(super) fn remove_mod_from_library(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| remove_mod(&game_root, mod_id, LibraryRetention::Discard));
        match result
        {
            Ok(removal)=> self.show_mod_removal(removal),
            Err(err) => self.record_error(err),
        }
    }

    /// Run the same review/compat preflight as the CLI and show the result.
    pub(super) fn add_file_winner(&mut self)
    {
        let pattern = self.inputs.winner_pattern.trim().to_string();
        let winner = self.inputs.winner_mod.trim().to_string();
        if pattern.is_empty() || winner.is_empty()
        {
            self.status = "enter both a destination pattern and a winning mod id".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, &pattern, Some(&winner))
        {
            Ok(())=> self.show_winner_set(&profile, &pattern, &winner),
            Err(err) => self.record_error(err),
        }
    }

    /// Append one patch operation from the editor fields. Same validation as
    /// the CLI: `add_profile_patch` parses the operation before saving it.
    pub(super) fn add_profile_patch_from_inputs(&mut self)
    {
        let target = self.inputs.patch.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "enter a target path for the patch".to_string();
            return;
        }
        let non_empty = |value: &str| {
            let trimmed = value.trim();
            return if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        };
        let operation = self.inputs.patch.operation.clone();
        let match_text = non_empty(&self.inputs.patch.match_text);
        let line = non_empty(&self.inputs.patch.line);
        let key = non_empty(&self.inputs.patch.key);
        let value = non_empty(&self.inputs.patch.value);
        let section = non_empty(&self.inputs.patch.section);
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match add_profile_patch(AddProfilePatch {
            game_root: &game_root,
            profile_name: &profile,
            target: &target,
            operation: &operation,
            match_text: match_text.as_deref(),
            line: line.as_deref(),
            key: key.as_deref(),
            value: value.as_deref(),
            section: section.as_deref(),
        })
        {
            Ok(()) => self.profile_patch_added(&profile, &operation, &target),
            Err(err) => self.record_error(err),
        }
    }

    fn profile_patch_added(&mut self, profile: &str, operation: &str, target: &str)
    {
        self.inputs.patch.match_text.clear();
        self.inputs.patch.line.clear();
        self.inputs.patch.key.clear();
        self.inputs.patch.value.clear();
        self.inputs.patch.section.clear();
        self.last_error = None;
        self.status = format!("{profile}: added {operation} patch for {target}");
        self.refresh();
    }

    /// Keep this mod's differing values for one conflicted file: build the same
    /// patch template `explain --patch-template` prints, restricted to this
    /// mod's losing lines, and merge it into the profile.
    pub(super) fn keep_conflict_values(&mut self, mod_id: &str, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let explanation = match explain_target_with_diff(&game_root, &profile, target, DifferenceDetail::Include)
        {
            Ok(explanation) => explanation,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let differences = losing_differences_for_mod(&explanation, mod_id, target);
        if differences.is_empty()
        {
            self.status = format!("{mod_id} has no differing values in {target}");
            return;
        }
        let document = patch_template_for_target(target, &differences);
        let operations = document
            .get("patches")
            .and_then(|patches| patches.get(target))
            .and_then(serde_json::Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        if operations == 0
        {
            self.status = format!(
                "{mod_id} has no keyed value to keep in {target} (identical copy or non-keyed lines only)"
            );
            return;
        }
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: kept {operations} value(s) from {mod_id} in {target}");
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Load the lines this mod loses in one conflicted file for the Conflicts
    /// tab's inline preview. The tab renders every frame; this disk work runs
    /// once per request and is stored on the open details window.
    pub(super) fn load_conflict_values(&mut self, mod_id: &str, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let explanation = match explain_target_with_diff(&game_root, &profile, target, DifferenceDetail::Include)
        {
            Ok(explanation) => explanation,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let differences = losing_differences_for_mod(&explanation, mod_id, target);
        if let Some(details) = self.mod_info.as_mut()
        {
            details.conflict_preview = Some((target.to_string(), differences));
        }
    }

    /// Load the profile's key=value configs for the remix form's discovery
    /// list (the configs command's data).
    pub(super) fn load_profile_configs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match list_profile_configs(
            &game_root,
            &profile,
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        {
            Ok(configs) =>
            {
                self.last_error = None;
                self.status = format!("{} config(s) in {profile}", configs.len());
                self.profile_panel.configs = Some(configs);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Load the settings that differ between a deployed config's winner and a
    /// losing provider, for the Play panel's preset remix form.
    pub(super) fn preview_preset_difference(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "preset remix needs a game-relative config target".to_string();
            return;
        }
        let overlay = self.inputs.preset.from.trim();
        let overlay_mod = if overlay.is_empty() { None } else { Some(overlay) };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match diff_profile_preset(PresetProfileDiffRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod,
        })
        {
            Ok(difference) => self.preset_diff_loaded(difference),
            Err(err) => self.record_error(err),
        }
    }

    /// Store a loaded preset diff for the remix form and report its size.
    fn preset_diff_loaded(&mut self, difference: PresetProfileDifference)
    {
        let count = difference.differences.len();
        let target = difference.target.clone();
        self.preset_diff = Some(difference);
        self.last_error = None;
        self.status = format!(
            "{}: {count} differing setting(s) in {target}",
            self.selected_profile
        );
    }

    /// Record the form's chosen settings from the losing provider as profile
    /// patches (an empty selector list takes every shared differing setting).
    pub(super) fn mix_preset_from_inputs(&mut self)
    {
        let selectors: Vec<String> = self
            .inputs
            .preset
            .only
            .split(',')
            .map(str::trim)
            .filter(|selector| !selector.is_empty())
            .map(str::to_string)
            .collect();
        self.mix_preset_selectors(&selectors);
    }

    /// Take one setting from the previewed losing provider immediately.
    pub(super) fn take_preset_setting(&mut self, identity: &str)
    {
        self.mix_preset_selectors(&[identity.to_string()]);
    }

    fn mix_preset_selectors(&mut self, selectors: &[String])
    {
        let target = self.inputs.preset.target.trim().to_string();
        let overlay = self.inputs.preset.from.trim().to_string();
        let missing_input = target.is_empty() || overlay.is_empty();
        if missing_input
        {
            self.status = "preset remix needs a target and a losing provider".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match mix_profile_preset(MixProfilePresetRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod: Some(&overlay),
            selectors,
            dry_run: false,
        })
        {
            Ok(mix) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {} setting(s) from {} in {}",
                    mix.operations, mix.overlay_mod, mix.target
                );
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Record which provider's package to apply for one shared external target,
    /// then reload the list so the decision shows immediately.
    pub(super) fn choose_step_provider(&mut self, target: &str, provider: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(choice) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: apply {} for {}",
                    choice.chosen.unwrap_or_default(),
                    choice.target
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Forget the recorded provider for one shared external target.
    pub(super) fn clear_step_provider(&mut self, target: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(removed) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared step choice for {removed}");
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Record the load-order-latest provider (what a file copy would keep) for
    /// every undecided shared external-tool target in the profile, the same
    /// decision `step-suggest --apply` writes, then reload the visible steps.
    pub(super) fn suggest_step_defaults(&mut self, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let recorded = suggest_step_choices(&game_root, &profile).and_then(|report| {
            let recorded = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
            Ok((report.undecided, recorded))
        });
        match recorded
        {
            Ok((0, _)) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: every shared external-tool target has a decision");
            }
            Ok((undecided, recorded)) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {recorded} load-order default(s) for {undecided} undecided external-tool target(s)"
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Load every game file this mod's external steps declare they write (the
    /// Steps tab's "External-tool writes" action), including targets only this
    /// mod writes. One profile-wide manifest scan per request, never per frame.
    pub(super) fn load_step_targets(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_manual_step_inventory(&game_root, &profile)
        {
            Ok(report) => self.step_targets_loaded(mod_id, report),
            Err(err) => self.record_error(err),
        }
    }

    /// Keep the profile's external-tool targets that involve this mod.
    fn step_targets_loaded(&mut self, mod_id: &str, report: ManualStepTargetReport)
    {
        let written: Vec<ManualStepTarget> = report
            .targets
            .into_iter()
            .filter(|target| target.providers.iter().any(|provider| provider == mod_id))
            .collect();
        self.last_error = None;
        self.status = format!(
            "{} declared external-tool target(s) for {mod_id}",
            written.len()
        );
        if let Some(details) = self.mod_info.as_mut()
        {
            details.step_targets = Some(written);
        }
    }

    /// Keep one keyed line from a losing provider as a profile patch: the
    /// Conflicts tab's per-line action beneath the inline preview, so a single
    /// setting can be chosen without taking the mod's whole file.
    pub(super) fn keep_conflict_line(
        &mut self,
        target: &str,
        line_text: &str,
        section: Option<&str>,
    )
    {
        let Some((key, value)) = key_value_of_line(line_text) else {
            self.status = format!(
                "no key/value setting in `{line_text}`; use `explain --patch-template` for this file"
            );
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let document = single_value_patch_document(target, &key, &value, section);
        match merge_patch_document(&game_root, &profile, &document, PatchMerge::Merge)
        {
            Ok(_)=> self.show_patch_kept(&profile, target, &key, section),
            Err(err) => self.record_error(err),
        }
    }

    /// Remove every patch operation for one target (the target stays in the
    /// editor so another operation can be added to it).
    pub(super) fn remove_profile_patches_for_target(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_profile_patches(&game_root, &profile, Some(target))
        {
            Ok(removed) => self.profile_patches_removed(&profile, target, removed),
            Err(err) => self.record_error(err),
        }
    }

    fn profile_patches_removed(&mut self, profile: &str, target: &str, removed: usize)
    {
        self.inputs.patch.target = target.to_string();
        self.last_error = None;
        self.status = format!("{profile}: removed {removed} patch op(s) for {target}");
        self.refresh();
    }

    /// Create a profile already bound to a launch variant (for example `eflc`).
    /// The name comes from the New profile box, or the variant id, with a
    /// numeric suffix when taken. The variant is also selected for this session.
    pub(super) fn create_profile_for_variant(&mut self, variant_id: &str)
    {
        let requested = {
            let typed = self.inputs.profiles.new.trim();
            if typed.is_empty()
            {
                variant_id.to_string()
            }
            else
            {
                typed.to_string()
            }
        };
        let base = safe_profile_name(&requested).name;
        let mut name = base.clone();
        let mut suffix = FIRST_SUFFIX;
        while self
            .state
            .profiles
            .iter()
            .any(|existing| existing == &name)
        {
            name = format!("{base}-{suffix}");
            suffix += 1;
        }
        let game_root = self.game_root();
        let result = create_profile(&game_root, &name).and_then(|()| {
            set_profile_variant(&game_root, &name, Some(variant_id.to_string()))
        });
        match result
        {
            Ok(())=> self.show_profile_created(name, variant_id),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn remove_file_winner(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, pattern, None)
        {
            Ok(())=> self.show_winner_cleared(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn add_ignore_pattern(&mut self)
    {
        let pattern = self.inputs.ignore_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to ignore".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_ignore_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn remove_ignore_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_ignore_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn add_skip_pattern(&mut self)
    {
        let pattern = self.inputs.skip_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to skip".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_skip_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn remove_skip_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_skip_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn preview_run_plan(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_run_plan(&game_root, &profile)
        {
            Ok(plan) => {
                let mut text = format!(
                    "{} file(s), {} across {} root(s)",
                    plan.files.total,
                    human_bytes(plan.total_bytes),
                    plan.roots.len()
                );
                if !plan.overwrites.is_empty()
                {
                    text.push_str(&format!(
                        "\n{} destination(s) are overwritten by later load order",
                        plan.overwrites.len()
                    ));
                }
                if !plan.missing_sources.is_empty()
                {
                    text.push_str(&format!(
                        "\n{} missing source(s)",
                        plan.missing_sources.len()
                    ));
                }
                if plan.files.skipped > 0 || plan.files.suppressed > 0
                {
                    text.push_str(&format!(
                        "\nnot copied: {} file(s) by skip_files pattern(s), {} by winner override(s)",
                        plan.files.skipped, plan.files.suppressed
                    ));
                }
                if plan.files.already_present > 0
                {
                    text.push_str(&format!(
                        "\nalready in place: {} file(s) from adopted identity root(s)",
                        plan.files.already_present
                    ));
                }
                if !plan.option_choices.is_empty()
                {
                    text.push_str(&format!(
                        "\n{} mod(s) offer option groups; their content is included only when chosen at import",
                        plan.option_choices.len()
                    ));
                }
                self.last_error = None;
                self.summaries.run_plan = Some(text);
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn create_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| create_baseline(&game_root));
        match result
        {
            Ok((path, count)) => {
                self.last_error = None;
                self.summaries.baseline =
                    Some(format!("baseline captured: {count} file(s) ({})", path.display()));
                self.status = "baseline captured".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn check_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| diff_baseline(&game_root));
        match result
        {
            Ok(Some(diff)) => {
                self.last_error = None;
                let mut text = format!(
                    "baseline: {} unchanged, {} changed, {} missing",
                    diff.unchanged,
                    diff.changed.len(),
                    diff.missing.len()
                );
                for path in diff.changed.iter().take(PATH_LIST_LIMIT)
                {
                    text.push_str(&format!("\nchanged {path}"));
                }
                for path in diff.missing.iter().take(PATH_LIST_LIMIT)
                {
                    text.push_str(&format!("\nmissing {path}"));
                }
                self.summaries.baseline = Some(text);
            }
            Ok(None) => {
                self.summaries.baseline = Some("no baseline yet".to_string());
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn request_prune_modloader(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Prune ModLoader profiles".to_string(),
            message: "Remove [Profiles.SAMM_*] sections for profiles that no longer exist? The edit is journaled and reversible.".to_string(),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneModloaderProfiles,
        });
    }

    pub(super) fn prune_modloader_profiles(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root).and_then(|_lock| {
            let prune = prune_stale_managed_profiles(&game_root)?;
            let Some(content) = prune.rendered else {
                return Ok(None);
            };
            let ini = game_root.join("modloader").join("modloader.ini");
            let journal = rewrite_game_file_journaled(
                &game_root,
                &ini,
                &content,
                "modloader-prune",
            )?;
            Ok(Some(journal))
        });
        match result
        {
            Ok(Some(journal)) => {
                self.last_error = None;
                self.status = format!("pruned ModLoader profiles; restore with {}", journal.display());
            }
            Ok(None) => {
                self.status = "no stale ModLoader profiles".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn record_saves_now(&mut self)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match record_current_saves(&game_root, &profile, &policy)
        {
            Ok(recorded) => {
                self.last_error = None;
                self.status = format!("recorded {recorded} save(s) for {profile}");
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn check_preflight(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match preflight_profile(&game_root, &profile, ForceMode::Unforced)
        {
            Ok(outcome) => {
                let blocked = outcome.is_blocked();
                let mut text = if outcome.blockers.is_empty()
                {
                    if outcome.warnings.is_empty()
                    {
                        format!("preflight clear for `{profile}`")
                    }
                    else
                    {
                        format!(
                            "preflight clear for `{profile}` ({} warning(s))",
                            outcome.warnings.len()
                        )
                    }
                }
                else
                {
                    format!("{} blocker(s) for `{profile}`", outcome.blockers.len())
                };
                for blocker in &outcome.blockers
                {
                    text.push_str("\n- ");
                    text.push_str(blocker);
                }
                for warning in &outcome.warnings
                {
                    text.push_str("\nwarning: ");
                    text.push_str(warning);
                }
                self.last_error = None;
                self.preflight_blocked = blocked;
                self.summaries.preflight = Some(text);
            }
            Err(err) => {
                self.summaries.preflight = None;
                self.preflight_blocked = false;
                self.record_error(err);
            }
        }
    }

    pub(super) fn collect_old_runs(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| run_gc(&game_root, DEFAULT_GC_KEEP, DryRun::Apply));
        match result
        {
            Ok(report) => {
                self.last_error = None;
                self.status = format!("collect: {}", report.summary());
                self.refresh();
                self.refresh_trash();
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn reconstruct_from_save_input(&mut self)
    {
        let typed = self.inputs.save.query.trim().to_string();
        let query = if typed.is_empty() {
            self.save_panel.files
                .first()
                .map(|save| save.path.clone())
                .unwrap_or_default()
        } else {
            typed
        };
        if query.is_empty()
        {
            self.status = "enter a save path or name to reconstruct".to_string();
            return;
        }
        let roots = crate::settings::default_mod_roots();
        if roots.is_empty()
        {
            self.status = "no mod roots configured; set mod_roots in the config".to_string();
            return;
        }
        let game_root = self.game_root();
        match reconstruct_save(&game_root, &query, &roots)
        {
            Ok(reconstruction) => {
                let mut text = format!(
                    "{} — {} candidate archive(s), timestamp inference",
                    reconstruction.save,
                    reconstruction.candidates.len()
                );
                if let Some(record) = &reconstruction.known_profile
                {
                    text.push_str(&format!("\nrecorded profile: {}", record.profile));
                }
                for candidate in reconstruction.candidates.iter().take(CANDIDATE_LIST_LIMIT)
                {
                    text.push_str(&format!(
                        "\n[{}] {} ({} before)",
                        candidate.confidence,
                        candidate.archive,
                        human_bytes(candidate.delta_seconds)
                    ));
                }
                self.last_error = None;
                self.summaries.reconstruction = Some(text);
            }
            Err(err) => {
                self.summaries.reconstruction = None;
                self.record_error(err);
            }
        }
    }

    pub(super) fn request_remove_mod(&mut self, mod_id: &str)
    {
        self.request_confirm(PendingConfirm { title: "Remove mod".to_string(), message: format!("Remove `{mod_id}` from profile `{}`? This is not undoable.", self.selected_profile), confirm_label: "Remove".to_string(), action: ConfirmAction::RemoveMod(mod_id.to_string()) });
    }

    pub(super) fn request_cleanup_selected(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back the selected run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanSelectedRun });
    }

    pub(super) fn request_cleanup_record(&mut self, record: PendingRunRecord)
    {
        self.request_confirm(PendingConfirm { title: "Clean temporary files".to_string(), message: "Roll back this run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean".to_string(), action: ConfirmAction::CleanRunRecord(record) });
    }

    pub(super) fn request_cleanup_finished(&mut self)
    {
        self.request_confirm(PendingConfirm { title: "Clean finished runs".to_string(), message: "Roll back every finished run and delete its materialized files from the game folder?".to_string(), confirm_label: "Clean finished".to_string(), action: ConfirmAction::CleanFinishedRuns });
    }
}
