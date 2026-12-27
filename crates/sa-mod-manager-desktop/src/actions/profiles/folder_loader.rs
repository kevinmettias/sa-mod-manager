//! A profile's ModLoader folder priorities and pruning of stale managed ModLoader profiles.

use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
};
use super::{state_directory, write_priority_overrides, acquire_run_lock, apply_folder_loader_priorities, prune_stale_managed_profiles, rewrite_game_file_journaled, GameFileRewrite};

impl ManagerWindow
{

    /// Set a ModLoader folder's priority for this profile (0 = disabled in
    /// ModLoader). Persisted to the profile's sidecar; applied to modloader.ini
    /// via [`Self::apply_folder_loader_priorities`].
    pub(crate) fn set_folder_loader_priority(&mut self, folder: &str, priority: i32)
    {
        // ModLoader matches folder names without case: the new value
        // replaces the folder's old one however it was spelled.
        self.priority_overrides
            .retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        self.priority_overrides
            .insert(folder.to_string(), priority);
        self.persist_priority_overrides();
    }
}

impl ManagerWindow
{

    pub(in crate::actions) fn persist_priority_overrides(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) =
            write_priority_overrides(&state_root, &profile, &self.priority_overrides)
        {
            self.record_error(err);
        }
    }
}

impl ManagerWindow
{

    /// Write this profile's ModLoader priority overrides into modloader.ini's
    /// active-profile Priority section.
    pub fn apply_folder_loader_priorities(&mut self)
    {
        let game_root = self.game_root();
        let run_lock = match acquire_run_lock(&game_root)
        {
            Ok(lock) => lock,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let loader_label = crate::workspace::loader_label(&game_root);
        match apply_folder_loader_priorities(&run_lock, &game_root, &self.priority_overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("applied {loader_label} priorities to the {loader_label} config");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn request_prune_folder_loader(&mut self)
    {
        let game_root = self.game_root();
        let loader_label = crate::workspace::loader_label(&game_root);
        let rules = crate::planning::LoaderRules::of_game(&game_root);
        let Some(profiles) = rules.profiles() else
        {
            self.status = format!("the config of {loader_label} keeps no profiles");
            return;
        };
        self.request_confirm(PendingConfirm {
            title: format!("Prune {loader_label} profiles"),
            message: format!(
                "Remove {} sections for profiles that no longer exist? The edit is journaled and reversible.",
                profiles.managed_sections()
            ),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneFolderLoaderProfiles,
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn prune_folder_loader_profiles(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let prune = prune_stale_managed_profiles(&game_root)?;
            let Some(content) = prune.rendered else {
                return Ok(None);
            };
            let Some(ini) = crate::workspace::folder_loader_layout(&game_root)
                .and_then(|layout| layout.config_file)
            else
            {
                return Ok(None);
            };
            let journal = rewrite_game_file_journaled(
                &run_lock,
                GameFileRewrite {
                    game_root: &game_root,
                    path: &ini,
                    content: &content,
                    // domain-vocabulary: allow: stable journal operation key
                    description: "loader-prune",
                },
            )?;
            Ok(Some(journal))
        });
        let loader_label = crate::workspace::loader_label(&game_root);
        match result
        {
            Ok(Some(journal)) => {
                self.last_error = None;
                self.status = format!("pruned {loader_label} profiles; restore with {}", journal.display());
            }
            Ok(None) => {
                self.status = format!("no stale {loader_label} profiles");
            }
            Err(err) => self.record_error(err),
        }
    }
}
