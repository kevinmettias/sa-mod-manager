impl SanAndreasModUi
{


    pub(super) fn run_panel(&mut self, ui: &mut egui::Ui)
    {
        self.run_panel_environment_section(ui);
        self.run_panel_skipped_files(ui);
        self.run_panel_ignore_files(ui);
        self.run_panel_winners(ui);
        self.run_panel_patches(ui);
        self.run_panel_preset_remix(ui);
        self.run_panel_cleanup_controls(ui);
        }
}

