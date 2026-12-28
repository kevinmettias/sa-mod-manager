//! Launching through the USVFS provider, and the Steam-window guard on launch buttons.

use eframe::egui;
use crate::views::switch::switch_line;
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
        fold_card(Icon::Content, "Virtual files", "Lays the mods over the game without copying them. Experimental").show(ui, |ui| {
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
                Icon::Check.show(ui, 16.0, colors.done);
                ui.label("The provider that lays the files over the game is there");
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
            notice(ui, Icon::Warning, colors.warning, &format!("{missing}{reason}"));
        }
        if !provider.available
        {
            return;
        }
        if !provider.write_isolation_supported
        {
            switch_line(ui, &mut self.vfs_accept_writes, "The game may change its own files and those of the mods");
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
        // A window the Steam prompt opened launches only through its Play.
        let is_allowed = is_complete && is_accepted && self.steam_launcher().is_none();
        let launch = ui.add_enabled_ui(is_allowed, |ui| return labeled_button(ui, Icon::Play, "Play with them once", Weight::Plain)).inner;
        if self.steam_play_only(launch).clicked()
        {
            self.start_vfs_launch(ui.ctx());
        }
    }

    /// Explain a launch button that a window the Steam prompt opened disables:
    /// a game started from this window keeps Steam's session open after it.
    pub(in crate::views) fn steam_play_only(&self, response: egui::Response) -> egui::Response
    {
        if self.steam_launcher().is_none()
        {
            return response;
        }
        return response.on_disabled_hover_text(
            "Opened from Steam: use Play through Steam, so Steam's session ends when the game does",
        );
    }
}
