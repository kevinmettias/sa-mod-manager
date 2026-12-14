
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
            Ok(preference) => self.after_prefer_conflict(winner, loser, preference),
            Err(err) => self.record_error(err),
        }
    }

    fn after_prefer_conflict(&mut self, winner: &str, loser: &str, preference: ConflictPreference)
    {
        self.last_error = None;
        self.status = match preference
        {
            ConflictPreference::Moved => format!("{loser} now loads after {winner}"),
            ConflictPreference::AlreadyLoadsAfter => format!("{loser} already loaded after {winner}; its copies already won"),
        };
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
            Ok(backups)=> self.show_state_backups(backups),
            Err(err) => self.record_error(err),
        }
    }

    pub(super) fn create_state_backup_now(&mut self)
    {
        let game_root = self.game_root();
        match create_state_backup(StateBackupTarget::Game(&game_root), "ui", "manual")
        {
            Ok(entry)=> self.show_state_backup_created(&entry),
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
            Ok(report)=> self.show_state_backup_restored(id, &report),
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
        let (manager, shim) = match Self::steam_intercept_request()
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
        let (manager, shim) = match Self::steam_intercept_request()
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
        let (manager, shim) = match Self::steam_intercept_request()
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

    fn steam_intercept_request() -> Result<(PathBuf, PathBuf), AppError>
    {
        let manager = std::env::current_exe()?;
        let shim = manager
            .parent()
            .map(|parent| parent.join("sa-mod-manager-shim.exe"))
            .unwrap_or_else(|| PathBuf::from("sa-mod-manager-shim.exe"));
        return Ok((manager, shim));
    }

}
