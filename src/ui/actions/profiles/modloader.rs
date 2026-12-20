//! A profile's ModLoader folder priorities and pruning of stale managed ModLoader profiles.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{state_directory, write_modloader_overrides, acquire_run_lock, apply_modloader_priorities, prune_stale_managed_profiles, rewrite_game_file_journaled, GameFileRewrite};

impl SanAndreasModUi
{

    /// Set a ModLoader folder's priority for this profile (0 = disabled in
    /// ModLoader). Persisted to the profile's sidecar; applied to modloader.ini
    /// via [`Self::apply_modloader_priorities`].
    pub(in crate::ui) fn set_modloader_priority(&mut self, folder: &str, priority: i32)
    {
        // ModLoader matches folder names without case: the new value
        // replaces the folder's old one however it was spelled.
        self.modloader_overrides
            .retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        self.modloader_overrides
            .insert(folder.to_string(), priority);
        self.persist_modloader_overrides();
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn persist_modloader_overrides(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) =
            write_modloader_overrides(&state_root, &profile, &self.modloader_overrides)
        {
            self.record_error(err);
        }
    }
}

impl SanAndreasModUi
{

    /// Write this profile's ModLoader priority overrides into modloader.ini's
    /// active-profile Priority section.
    pub(in crate::ui) fn apply_modloader_priorities(&mut self)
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
        match apply_modloader_priorities(&run_lock, &game_root, &self.modloader_overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = "applied ModLoader priorities to the ModLoader config".to_string();
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_prune_modloader(&mut self)
    {
        self.request_confirm(PendingConfirm {
            title: "Prune ModLoader profiles".to_string(),
            message: "Remove [Profiles.SAMM_*] sections for profiles that no longer exist? The edit is journaled and reversible.".to_string(),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneModloaderProfiles,
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn prune_modloader_profiles(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root).and_then(|run_lock| {
            let prune = prune_stale_managed_profiles(&game_root)?;
            let Some(content) = prune.rendered else {
                return Ok(None);
            };
            let Some(ini) = crate::workspace::modloader_layout(&game_root)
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
                    description: "modloader-prune",
                },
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
}
