
impl SanAndreasModUi
{

    pub(super) fn reload_state(&mut self) -> Result<(), AppError>
    {
        let state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        if !state
            .profiles
            .iter()
            .any(|name| name == &self.selected_profile)
        {
            let active = read_active_profile(&self.game_root());
            self.selected_profile = if state.profiles.iter().any(|name| name == &active)
            {
                active
            }
            else
            {
                state
                    .profiles
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "default".to_string())
            };
            self.state = load_ui_state(&self.game_root(), &self.selected_profile)?;
        }
        else
        {
            self.state = state;
        }
        self.refresh_pending_runs();
        self.telemetry =
            load_telemetry_summary(&self.game_root(), self.pending_runs.len()).unwrap_or_default();
        // Any edit that reloads state (toggle, reorder, import, profile switch)
        // can change what materializes, so drop the cached content index; the
        // viewer re-scans on demand.
        self.content.index = None;
        self.content.updates = None;
        // Overwrite/compat badges come from the per-profile revision cache (or a
        // cheap recompute), so they never wait for a manual content scan.
        self.refresh_badge_caches();
        self.modloader_priorities = None;
        self.overwrite_files = Vec::new();
        self.modloader_log = None;
        self.cleo_diagnostics = None;
        // The environment's staleness depends on the profile; re-read it on the
        // next Play-tab visit rather than trusting a pre-edit status.
        self.environment = None;
        self.executables = read_executables(&state_directory(&self.game_root()));
        // Save-set names feed the per-launch picker; re-read with the rest of
        // the profile state so an external create/branch shows up.
        self.save_panel.sets = list_save_sets(&self.game_root()).unwrap_or_default();
        self.mod_meta = read_mod_meta(&state_directory(&self.game_root()));
        self.display_records = read_display_meta(&state_directory(&self.game_root()));
        self.thumbnails.retain_existing();
        if self.profile_panel.display_loaded_for != self.selected_profile
        {
            let display = self
                .state
                .profile_displays
                .get(&self.selected_profile)
                .cloned()
                .unwrap_or_default();
            self.profile_panel.title_edit = display.title.unwrap_or_default();
            self.profile_panel.description_edit = display.description.unwrap_or_default();
            self.profile_panel.display_loaded_for = self.selected_profile.clone();
        }
        self.separators =
            read_separators(&state_directory(&self.game_root()), &self.selected_profile);
        self.modloader_overrides =
            read_modloader_overrides(&state_directory(&self.game_root()), &self.selected_profile);
        // Keep the run-target selection in range if a tool was removed elsewhere.
        if self.selected_run_target > self.executables.len()
        {
            self.selected_run_target = 0;
        }
        return Ok(());
    }
}

