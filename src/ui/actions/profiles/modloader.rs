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
        let loader_label = crate::workspace::loader_label(&game_root);
        match apply_modloader_priorities(&run_lock, &game_root, &self.modloader_overrides)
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

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_prune_modloader(&mut self)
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
                    // domain-vocabulary: allow: stable journal operation key
                    description: "modloader-prune",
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
