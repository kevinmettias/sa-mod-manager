//! The game folder in use and reloading everything profile-scoped from disk.

use super::{PathBuf, AppError, read_active_profile, read_executables, state_directory, list_save_sets, read_mod_meta, read_display_meta, read_separators, read_priority_overrides};
use super::super::state::load_ui_state;
use super::{ManagerWindow, load_telemetry_summary};
use super::startup::suggested_tool_archive;

impl ManagerWindow
{

    /// The open game as its package knows it, without waiting for the disk while a page is
    /// drawn.
    pub(crate) fn open_game(&self) -> std::sync::Arc<crate::game::GameContext>
    {
        return self.resolved.of(&self.game_root());
    }

    pub(crate) fn game_root(&self) -> PathBuf
    {
        let trimmed_root = self.inputs.game_root.trim();
        return PathBuf::from(trimmed_root);
    }
}

impl ManagerWindow
{

    pub(crate) fn refresh(&mut self)
    {
        self.refresh_doctor();
        match self.reload_state()
        {
            Ok(()) => {
                self.status = self
                    .pending_cleanup_summary()
                    .unwrap_or_else(|| "ready".to_string());
            }
            Err(err) => self.status = err.to_string(),
        }
    }
}

impl ManagerWindow
{

    /// Follow the picker to `profile` after an action that created, copied,
    /// renamed or deleted one, and reload everything profile-scoped for it.
    /// The action's own reload ran under the old selection, which may no
    /// longer exist; without this the UI would hold another profile's mods,
    /// separators and ModLoader overrides under the new name. The action's
    /// status message is kept.
    pub(crate) fn select_profile_after_action(&mut self, profile: String)
    {
        self.selected_profile = profile;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn reload_state(&mut self) -> Result<(), AppError>
    {
        let game_root = self.game_root();
        let is_same_game = self.profile_game == game_root;
        let profile = if is_same_game
        {
            self.selected_profile.clone()
        }
        else
        {
            read_active_profile(&game_root)
        };
        // A folder that cannot be opened leaves the selection as it is.
        let state = load_ui_state(&game_root, &profile)?;
        self.selected_profile = profile;
        if !is_same_game
        {
            self.inputs.tool_package.archive = suggested_tool_archive(&game_root);
        }
        self.profile_game = game_root;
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
        // can change what materializes, so the files are read again.
        self.outdate_content();
        self.shared_files.look_again();
        // Overwrite/compat badges come from the per-profile revision cache (or a
        // cheap recompute), so they never wait for a manual content scan.
        self.refresh_badge_caches();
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
        self.profile_panel.is_active = read_active_profile(&self.game_root()) == self.selected_profile;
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
            // The fields begin with what is kept, so that nothing is lost by keeping them again.
            let [arguments, program, variant] = self.saved_start();
            self.inputs.launch_args = arguments;
            self.inputs.launch_executable = program;
            self.inputs.profiles.variant = variant;
        }
        self.separators =
            read_separators(&state_directory(&self.game_root()), &self.selected_profile);
        self.priority_overrides =
            read_priority_overrides(&state_directory(&self.game_root()), &self.selected_profile);
        // Keep the run-target selection in range if a tool was removed elsewhere.
        if self.selected_run_target > self.executables.len()
        {
            self.selected_run_target = 0;
        }
        return Ok(());
    }
}
