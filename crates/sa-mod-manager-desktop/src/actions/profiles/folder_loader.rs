//! A profile's ModLoader folder priorities and pruning of stale managed ModLoader profiles.

use std::collections::BTreeMap;
use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
};
use super::{state_directory, write_priority_overrides, acquire_run_lock, apply_folder_loader_priorities, prune_stale_managed_profiles, rewrite_game_file_journaled, GameFileRewrite};

impl ManagerWindow
{

    /// Give several folders their numbers at once, as when one goes between two others.
    pub(crate) fn set_folder_loader_priorities(&mut self, numbers: &[(String, i32)])
    {
        for (folder, _) in numbers
        {
            self.priority_overrides.retain(|existing, _| return !existing.eq_ignore_ascii_case(folder));
        }
        self.priority_overrides.extend(numbers.iter().cloned());
        self.persist_priority_overrides();
    }

    /// Set a ModLoader folder's priority for this profile (0 = disabled in
    /// ModLoader), or let it follow the order of the mods again with none.
    /// Persisted to the profile's sidecar; applied to modloader.ini via
    /// [`Self::apply_folder_loader_priorities`].
    pub(crate) fn set_folder_loader_priority(&mut self, folder: &str, priority: Option<i32>)
    {
        // ModLoader matches folder names without case: the new value
        // replaces the folder's old one however it was spelled.
        self.priority_overrides
            .retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        self.priority_overrides
            .extend(priority.map(|priority| return (folder.to_string(), priority)));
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

    /// Write the number of each folder of this profile into modloader.ini's
    /// active-profile Priority section.
    pub(crate) fn apply_folder_loader_priorities(&mut self, numbers: &BTreeMap<String, i32>)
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
        match apply_folder_loader_priorities(&run_lock, &game_root, numbers)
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

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::preferences::UiPreferences;
    use crate::prelude::{FixtureValue, read_priority_overrides};
    use crate::test_support::test_fixture_root;

    #[test]
    fn a_number_that_was_given_can_be_taken_back()
    {
        let root = test_fixture_root("priority-taken-back");
        std::fs::create_dir_all(state_directory(&root)).fixture("create the folder of the manager");
        let mut window = ManagerWindow::new(root.clone(), UiPreferences::default());
        let kept = |window: &ManagerWindow| return read_priority_overrides(&state_directory(&root), &window.selected_profile);

        window.set_folder_loader_priority("Some Mod", Some(7));
        window.set_folder_loader_priority("some mod", Some(9));
        assert_eq!(kept(&window), BTreeMap::from([("some mod".to_string(), 9)]), "one folder, however it is spelled");

        window.set_folder_loader_priority("SOME MOD", None);
        assert!(kept(&window).is_empty(), "it follows the order of the mods again");
        std::fs::remove_dir_all(&root).fixture("remove the game folder");
    }
}
