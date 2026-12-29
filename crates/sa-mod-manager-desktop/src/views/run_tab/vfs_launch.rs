//! Launching through the USVFS provider, and why a window opened from Steam does not launch by itself.

use eframe::egui;
use crate::views::switch::switch_line;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{fold_card, notice, told};
use super::super::super::window::ManagerWindow;
use super::vfs_provider_status;
use crate::theme::colors;

impl ManagerWindow
{

    /// The virtual files of a profile that is played another way now. Nothing where no
    /// provider is installed: there is nothing to do with them then.
    pub(super) fn run_panel_vfs(&mut self, ui: &mut egui::Ui)
    {
        if !vfs_provider_status().available
        {
            return;
        }
        fold_card(Icon::Content, &hints::launch::VIRTUAL_FILES, "Lays the mods over the game without copying them. Experimental").show(ui, |ui| {
            self.virtual_files(ui, true);
        });
    }

    /// Whether the mods can be laid over the game on this computer. `can_launch` is for a
    /// profile that Play starts another way.
    pub(super) fn virtual_files(&mut self, ui: &mut egui::Ui, can_launch: bool)
    {
        let provider = vfs_provider_status();
        let is_complete = provider.available && provider.mount_supported && provider.launch_supported;
        let colors = colors(ui);
        if is_complete
        {
            ui.horizontal(|ui| {
                Icon::Check.show(ui, 16.0, colors.done).explained(&hints::launch::VIRTUAL_READY);
                ui.label("The provider that lays the files over the game is there").explained(&hints::launch::VIRTUAL_READY);
            });
        }
        else
        {
            let missing = if !provider.available
            {
                "The provider that lays files over the game is not installed, so this profile cannot be played this way."
            }
            else if !provider.mount_supported
            {
                "The provider that is installed cannot lay files over a game, so this profile cannot be played this way."
            }
            else
            {
                "The provider that is installed cannot start a game, so this profile cannot be played this way."
            };
            let reason = provider.reason.as_ref().map(|reason| return format!("\n{reason}")).unwrap_or_default();
            notice(ui, Icon::Warning, colors.warning, &format!("{missing}{reason}")).explained(&hints::launch::VIRTUAL_MISSING);
        }
        if !provider.available
        {
            return;
        }
        if !provider.write_isolation_supported
        {
            switch_line(ui, &mut self.vfs_accept_writes, "The game may change its own files and those of the mods")
                .explained(&hints::launch::VIRTUAL_WRITES);
            told(
                ui,
                "New files that the game writes go to a folder of the manager. One that is there already can be changed in its place, in the game \
                 and in the library; the files of the mods are checked for that after the run. An isolated copy has none of this.",
            );
        }
        if !can_launch
        {
            return;
        }
        let is_accepted = provider.write_isolation_supported || self.vfs_accept_writes;
        let why_not = if !is_complete
        {
            "The provider on this computer cannot do it."
        }
        else if !is_accepted
        {
            "Turn on the switch above first. It allows the game to change files."
        }
        else
        {
            self.why_only_steam()
        };
        let launch = ui.add_enabled_ui(why_not.is_empty(), |ui| return labeled_button(ui, Icon::Play, "Play with them once", Weight::Plain)).inner;
        if launch.explained(hints::launch::VIRTUAL_PLAY.refused(why_not)).clicked()
        {
            self.start_vfs_launch(ui.ctx());
        }
    }

    /// Why a window that the Steam prompt opened launches only through its Play: a game
    /// started from this window keeps Steam's session open after it. Empty in any other.
    pub(in crate::views) fn why_only_steam(&self) -> &'static str
    {
        if self.steam_launcher().is_none()
        {
            return "";
        }
        return "The manager was opened from Steam. Use “Play through Steam”, so that Steam's session ends when the game does.";
    }
}
