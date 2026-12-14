//! Launching through the USVFS provider, and the Steam-window guard on launch buttons.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::vfs_provider_status;

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn run_panel_vfs(&mut self, ui: &mut egui::Ui)
    {
        let provider = vfs_provider_status();
        ui.collapsing("Virtual filesystem (USVFS provider)", |ui| {
            ui.weak(format!(
                "provider: available={} mount={} launch={} write_isolation={}",
                provider.available,
                provider.mount_supported,
                provider.launch_supported,
                provider.write_isolation_supported
            ));
            if let Some(reason) = &provider.reason
            {
                ui.weak(reason);
            }
            let isolation = provider.write_isolation_supported;
            if !isolation
            {
                ui.checkbox(
                    &mut self.vfs_accept_writes,
                    "I understand existing base and mod-source files can be written",
                );
                ui.weak(
                    "The provider redirects new files to a manager-owned overwrite \
                     directory, but in-place writes to existing files are not isolated. \
                     Mounted library sources are verified and reported as drift after the \
                     run; use an isolated environment when write isolation is required.",
                );
            }
            let writable = isolation || self.vfs_accept_writes;
            // A window the Steam prompt opened launches only through its Play.
            let launchable_here = writable && self.steam_handoff.is_none();
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            let launch = ui
                .add_enabled(
                    provider.available
                        && provider.mount_supported
                        && provider.launch_supported
                        && launchable_here,
                    egui::Button::new("Launch through VFS"),
                )
                .on_hover_text(
                    "Mount the profile's overlay plan and launch the game through the \
                     provider; waits for the game to exit",
                );
            if self.steam_play_only(launch).clicked()
            {
                self.start_vfs_launch(ui.ctx());
            }
            ui.weak("Experimental; verify the game and logs before relying on it.");
        });
    }

    /// Explain a launch button that a window the Steam prompt opened disables:
    /// a game started from this window keeps Steam's session open after it.
    pub(in crate::ui::views) fn steam_play_only(&self, response: egui::Response) -> egui::Response
    {
        if self.steam_handoff.is_none()
        {
            return response;
        }
        return response.on_disabled_hover_text(
            "Opened from Steam: use Play through Steam, so Steam's session ends when the game does",
        );
    }
}
