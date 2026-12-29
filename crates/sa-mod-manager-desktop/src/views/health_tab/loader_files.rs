//! The loader files that were put into the game folder for good, each mod with
//! the way to take its files out again.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, fold_card, told};
use super::BootstrapInstallStatus;
use crate::theme::colors;

/// What became of the files since they were put there.
fn state_of(install: &BootstrapInstallStatus) -> String
{
    let count = |count: usize| return if count == 1 { "1 file".to_string() } else { format!("{count} files") };
    if install.in_progress
    {
        return "Not finished: take it out to begin again".to_string();
    }
    let mut parts = vec![count(install.files.len())];
    if install.missing > 0
    {
        parts.push(format!("{} gone", count(install.missing)));
    }
    if install.changed > 0
    {
        parts.push(format!("{} changed since", count(install.changed)));
    }
    parts.push(format!("installed {}", ago(install.installed_unix)));
    return parts.join("  ·  ");
}

impl ManagerWindow
{
    pub(in crate::views) fn loader_files_card(&mut self, ui: &mut egui::Ui)
    {
        let installs = self.health_check.loader_installs();
        let about = match installs
        {
            [] => "Nothing was installed from here".to_string(),
            [only] => self.title_of_mod(&only.mod_id),
            several => format!("From {} mods", several.len()),
        };
        let mut taken_out = None;
        fold_card(Icon::Game, &hints::health::LOADER_FILES, &about).show(ui, |ui| {
            told(ui, "Windows loads these files before the game starts, so a run does not copy them.");
            for install in installs
            {
                let is_whole = !install.in_progress && install.missing == 0 && install.changed == 0;
                let color = if is_whole { colors(ui).done } else { colors(ui).warning };
                let (title, state) = (self.title_of_mod(&install.mod_id), state_of(install));
                let line = ListLine { icon: if is_whole { Icon::Check } else { Icon::Warning }, color, title: &title, told: &state, is_chosen: false };
                let is_refused = !is_whole && !install.in_progress;
                let why_not = if is_refused { "A file is gone or was changed since, so it would stop and change nothing" } else { "" };
                let response = line.show(ui, |ui| {
                    if labeled_button(ui, Icon::Remove, "Take out", Weight::Plain).explained(hints::health::TAKE_OUT.refused(why_not)).clicked()
                    {
                        taken_out = Some(install.mod_id.clone());
                    }
                });
                let files: Vec<&str> = install.files.iter().map(|file| return file.destination.as_str()).collect();
                response.explained(hints::health::LOADER_INSTALL.named(&title).now(files.join("\n")));
            }
        });
        if let Some(mod_id) = taken_out
        {
            self.request_take_out_loader_files(&mod_id);
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::unix_now;

    #[test]
    fn an_install_says_what_became_of_its_files()
    {
        let install = |missing: usize, changed: usize, in_progress: bool| return BootstrapInstallStatus {
            mod_id: "essentials".to_string(),
            installed_unix: unix_now(),
            in_progress,
            state: String::new(),
            files: Vec::new(),
            changed,
            missing,
        };
        assert!(state_of(&install(0, 0, false)).starts_with("0 files  ·  installed "));
        assert!(state_of(&install(1, 2, false)).starts_with("0 files  ·  1 file gone  ·  2 files changed since  ·  "));
        assert_eq!(state_of(&install(1, 2, true)), "Not finished: take it out to begin again");
    }
}
