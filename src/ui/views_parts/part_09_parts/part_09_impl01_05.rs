
impl SanAndreasModUi
{

    fn run_panel_vfs(&mut self, ui: &mut egui::Ui)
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
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if ui
                .add_enabled(
                    provider.available
                        && provider.mount_supported
                        && provider.launch_supported
                        && writable,
                    egui::Button::new("Launch through VFS"),
                )
                .on_hover_text(
                    "Mount the profile's overlay plan and launch the game through the \
                     provider; waits for the game to exit",
                )
                .clicked()
            {
                self.start_vfs_launch(ui.ctx());
            }
            ui.weak("Experimental; verify the game and logs before relying on it.");
        });
    }
}

