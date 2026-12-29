//! The copy of the game that an isolated profile is played from: whether it is there and in
//! step with the profile, and what can be done with it.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{counted, fold_card, notice, told};
use super::super::paths::show_in_folder;
use super::super::progress_marks::{progress_bar, share_of};
use super::{CowStatus, human_bytes};
use crate::theme::colors;
use std::path::Path;

/// How the copy stands, for the one who wants to play from it.
#[derive(Debug, PartialEq, Eq)]
enum CopyState
{
    NotBuilt,
    /// The next launch builds it anew, and why.
    Behind(&'static str),
    Ready,
}

fn state_of(status: Option<&CowStatus>) -> CopyState
{
    return match status.filter(|status| return status.built)
    {
        None => CopyState::NotBuilt,
        Some(status) if status.stale && status.game_version_changed => CopyState::Behind("The game was updated since the copy was made."),
        Some(status) if status.stale => CopyState::Behind("The profile changed since the copy was made."),
        Some(_) => CopyState::Ready,
    };
}

/// What the copy is made of: `3,214 files of the game and 212 of mods, 1.2 GB copied`.
fn made_of(status: &CowStatus) -> Option<String>
{
    let stats = &status.manifest.as_ref()?.stats;
    let of_game = counted(stats.base.files, "file of the game", "files of the game");
    return Some(format!("{of_game} and {}, {} copied", counted(stats.overlay_files, "of mods", "of mods"), human_bytes(stats.copied_bytes)));
}

/// What a copy that is not all its own shares, and with whom.
fn shared_files(status: &CowStatus) -> String
{
    let linked = status.manifest.as_ref().map_or(0, |manifest| return manifest.stats.base.linked);
    if linked == 0
    {
        return "It shares files with the library of mods, so a program that writes into one of them changes the mod too.".to_string();
    }
    let files = counted(linked, "of its files is", "of its files are");
    return format!("{files} shared with the game folder, so a program that writes into one of them changes the game too. A copy that is made anew shares none.");
}

impl ManagerWindow
{
    fn copy_of_profile(&self) -> Option<CowStatus>
    {
        return self.environment.as_ref().filter(|(name, _)| return *name == self.selected_profile).map(|(_, status)| return status.clone());
    }

    /// The copy of a profile that is played from it, below the choice of that way.
    pub(super) fn isolated_copy(&mut self, ui: &mut egui::Ui)
    {
        let status = self.copy_of_profile();
        self.state_of_copy(ui, status.as_ref(), true);
        self.copy_commands(ui, status.as_ref(), false);
    }

    /// A copy that was made before, for a profile that is played another way now.
    pub(super) fn unused_copy(&mut self, ui: &mut egui::Ui)
    {
        let Some(status) = self.copy_of_profile().filter(|status| return status.built) else
        {
            return;
        };
        fold_card(Icon::Folder, &hints::launch::ISOLATED_COPY, "Made for this profile, which is not played from it now").show(ui, |ui| {
            self.state_of_copy(ui, Some(&status), false);
            self.copy_commands(ui, Some(&status), true);
        });
    }

    fn state_of_copy(&self, ui: &mut egui::Ui, status: Option<&CowStatus>, is_used: bool)
    {
        let colors = colors(ui);
        let progress = self.environment_progress.as_ref().and_then(|slot| return slot.lock().ok()?.clone());
        if let Some(progress) = progress
        {
            told(ui, &format!("{}: {} of {} files", progress.phase, progress.files_done, progress.files_total));
            let width = ui.available_width();
            progress_bar(ui, width, share_of(progress.files_done, progress.files_total)).explained(&hints::launch::COPY_PROGRESS);
            return;
        }
        match state_of(status)
        {
            CopyState::NotBuilt => told(ui, "There is no copy yet. The first launch makes it, which can take some minutes. It can be made now as well."),
            CopyState::Behind(why) =>
            {
                let then = if is_used { " The next launch makes it anew, which can take some minutes." } else { "" };
                notice(ui, Icon::Clock, colors.warning, &format!("{why}{then}")).explained(&hints::launch::COPY_BEHIND);
            }
            CopyState::Ready =>
            {
                let made = status.and_then(|status| return status.manifest.as_ref()).map(|manifest| return ago(manifest.created_unix));
                ui.horizontal(|ui| {
                    Icon::Check.show(ui, 16.0, colors.done).explained(&hints::launch::COPY_READY);
                    let words = made.map_or_else(|| return "The copy is ready".to_string(), |made| return format!("The copy is ready, made {made}"));
                    ui.label(words).explained(&hints::launch::COPY_READY);
                });
            }
        }
        let Some(status) = status.filter(|status| return status.built) else
        {
            return;
        };
        if let Some(made_of) = made_of(status)
        {
            ui.add(egui::Label::new(crate::theme::muted(ui, made_of)).wrap()).explained(&hints::launch::COPY_PARTS);
        }
        if !status.write_isolated
        {
            notice(ui, Icon::Warning, colors.warning, &shared_files(status)).explained(&hints::launch::COPY_SHARES);
        }
        match &self.summaries.environment_verify
        {
            Some(report) if report.ok => told(ui, "Checked: every file is as it was made."),
            Some(report) =>
            {
                let words = format!(
                    "Checked: {} missing and {} changed. Make the copy anew.",
                    counted(report.missing.len(), "file is", "files are"),
                    counted(report.changed.len(), "is", "are")
                );
                notice(ui, Icon::Warning, colors.danger, &words).explained(&hints::launch::COPY_DIFFERS);
            }
            None => {}
        }
    }

    fn copy_commands(&mut self, ui: &mut egui::Ui, status: Option<&CowStatus>, can_launch: bool)
    {
        let is_built = status.is_some_and(|status| return status.built);
        let is_idle = !self.is_busy();
        let why_not = if is_idle { "" } else { "Something else is still being done. Wait until that has ended." };
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(is_idle, |ui| {
                let make = if is_built { &hints::launch::COPY_MAKE_ANEW } else { &hints::launch::COPY_MAKE };
                if labeled_button(ui, Icon::Copy, make.name, Weight::Plain).explained(make.refused(why_not)).clicked()
                {
                    self.build_environment_now(ui.ctx());
                }
                if !is_built
                {
                    return;
                }
                if labeled_button(ui, Icon::Check, "Check its files", Weight::Plain).explained(hints::launch::COPY_CHECK.refused(why_not)).clicked()
                {
                    self.verify_environment_now(ui.ctx());
                }
                if can_launch
                {
                    let steam_only = self.why_only_steam();
                    let launch = ui.add_enabled_ui(steam_only.is_empty(), |ui| return labeled_button(ui, Icon::Play, "Play from it once", Weight::Plain)).inner;
                    let why_not = if is_idle { steam_only } else { why_not };
                    if launch.explained(hints::launch::COPY_PLAY_ONCE.refused(why_not)).clicked() && !self.try_request_managed_environment_launch(ui.ctx())
                    {
                        self.launch_environment_now();
                    }
                }
                if let Some(root) = status.map(|status| return status.environment_root.as_str())
                    && labeled_button(ui, Icon::Folder, "Show it", Weight::Plain).explained(hints::launch::COPY_SHOW.about(root).refused(why_not)).clicked()
                {
                    show_in_folder(Path::new(root));
                }
                if labeled_button(ui, Icon::Remove, "Delete…", Weight::Plain).explained(hints::launch::COPY_DELETE.refused(why_not)).clicked()
                {
                    self.request_delete_environment();
                }
            });
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_copy_that_is_behind_says_why()
    {
        let built = CowStatus { built: true, ..CowStatus::default() };
        assert_eq!(state_of(None), CopyState::NotBuilt);
        assert_eq!(state_of(Some(&CowStatus::default())), CopyState::NotBuilt);
        assert_eq!(state_of(Some(&built)), CopyState::Ready);
        let behind = CowStatus { stale: true, ..built };
        assert_eq!(state_of(Some(&behind)), CopyState::Behind("The profile changed since the copy was made."));
        let updated = CowStatus { game_version_changed: true, ..behind };
        assert_eq!(state_of(Some(&updated)), CopyState::Behind("The game was updated since the copy was made."));
    }
}
