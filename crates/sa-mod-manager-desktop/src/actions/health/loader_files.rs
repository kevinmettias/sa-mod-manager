//! Putting the loader files of a mod into the game folder, and taking them out
//! again. A run does not copy such files, because Windows loads them before the
//! game starts.

use super::super::super::window::{ConfirmAction, ManagerWindow, PendingConfirm};
use super::{AppError, BootstrapInstallReport, DryRun, install_bootstrap, uninstall_bootstrap};

/// The files that this would change, by their place in the game folder.
fn changed_files(report: &BootstrapInstallReport) -> Vec<&str>
{
    let changed = report.actions.iter().filter(|action| return action.action != "unchanged");
    return changed.map(|action| return action.destination.as_str()).collect();
}

impl ManagerWindow
{
    pub(crate) fn title_of_mod(&self, mod_id: &str) -> String
    {
        let title = self.mod_display(mod_id).title;
        return if title.is_empty() { mod_id.to_string() } else { title };
    }

    /// Ask before files go into the game folder, and name them.
    pub(crate) fn request_install_loader_files(&mut self, mod_id: &str)
    {
        let title = self.title_of_mod(mod_id);
        match install_bootstrap(&self.game_root(), mod_id, DryRun::Check)
        {
            Ok(planned) => self.request_confirm(PendingConfirm {
                title: "Install into the game folder".to_string(),
                message: format!(
                    "Put {} from {title} into the game folder? A file that is replaced is kept, and Health takes everything out again.",
                    changed_files(&planned).join(", ")
                ),
                confirm_label: "Install".to_string(),
                action: ConfirmAction::InstallLoaderFiles(mod_id.to_string()),
            }),
            Err(error) => self.record_error(error),
        }
    }

    pub(crate) fn install_loader_files(&mut self, mod_id: &str)
    {
        let installed = install_bootstrap(&self.game_root(), mod_id, DryRun::Apply);
        self.show_loader_files_changed(installed, "is in the game folder now", "are in the game folder now");
    }

    /// Ask before the files of an install leave the game folder.
    pub(crate) fn request_take_out_loader_files(&mut self, mod_id: &str)
    {
        let title = self.title_of_mod(mod_id);
        self.request_confirm(PendingConfirm {
            title: "Take out of the game folder".to_string(),
            message: format!("Take the files of {title} out of the game folder, and bring back what they replaced?"),
            confirm_label: "Take out".to_string(),
            action: ConfirmAction::TakeOutLoaderFiles(mod_id.to_string()),
        });
    }

    pub(crate) fn take_out_loader_files(&mut self, mod_id: &str)
    {
        let taken_out = uninstall_bootstrap(&self.game_root(), mod_id, DryRun::Apply);
        self.show_loader_files_changed(taken_out, "is out of the game folder", "are out of the game folder");
    }

    fn show_loader_files_changed(&mut self, result: Result<BootstrapInstallReport, AppError>, one: &str, several: &str)
    {
        match result
        {
            Ok(report) =>
            {
                let files = changed_files(&report);
                self.status = format!("{} {}", files.join(", "), if files.len() == 1 { one } else { several });
                self.last_error = None;
                self.refresh();
                self.refresh_doctor();
            }
            Err(error) => self.record_error(error),
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::preferences::UiPreferences;
    use crate::prelude::{FixtureValue, state_directory};
    use crate::test_support::test_fixture_root;
    use std::fs;

    #[test]
    fn a_missing_file_is_installed_after_a_question_and_can_be_taken_out()
    {
        let game = test_fixture_root("loader-files");
        let source = game.join("library");
        let mod_folder = state_directory(&game).join("mods").join("essentials");
        fs::create_dir_all(&source).fixture("create the mod");
        fs::create_dir_all(&mod_folder).fixture("create its record");
        fs::write(source.join("bass.dll"), b"library").fixture("write its file");
        let root = serde_json::json!({ "source": ".", "target": ".", "kind": "bootstrap", "enabled": true, "optional": false });
        let record = serde_json::json!({ "version": 1, "id": "essentials", "package": "x", "source_root": source, "enabled": true, "install_roots": [root] });
        fs::write(mod_folder.join("mod.json"), record.to_string()).fixture("write its record");
        let mut window = ManagerWindow::new(game.clone(), UiPreferences::default());

        window.request_install_loader_files("essentials");
        let question = window.pending_confirm.take().fixture("it asks first");
        assert!(question.message.contains("bass.dll"), "{}", question.message);
        assert!(!game.join("bass.dll").exists(), "and does nothing until it is answered");
        window.run_confirmed_action(question.action);
        assert!(game.join("bass.dll").is_file(), "{:?}", window.last_error);

        window.request_take_out_loader_files("essentials");
        let question = window.pending_confirm.take().fixture("it asks again");
        window.run_confirmed_action(question.action);
        assert!(!game.join("bass.dll").exists(), "{:?}", window.last_error);
        fs::remove_dir_all(&game).fixture("remove the game");
    }
}
