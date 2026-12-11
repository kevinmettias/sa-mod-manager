
impl SanAndreasModUi
{

    /// MO2's "overwrite": game-folder files under mod areas that no enabled mod
    /// provides â€” installed by hand or left by a tool. Computed on the last
    /// content scan; the manager never touches these, so they persist across runs.
    fn overwrite_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Unmanaged Files (Overwrite)");
        if self.content.index.is_none()
        {
            ui.weak("Run Analyze content (left panel) to detect unmanaged files.");
            return;
        }
        if self.overwrite_files.is_empty()
        {
            ui.label(
                "No unmanaged files under modloader/ or cleo/ â€” everything there is provided by an \
                 enabled mod or is loader infrastructure.",
            );
            return;
        }
        ui.label(format!(
            "{} file(s) under modloader/ or cleo/ that no enabled mod in this profile provides. \
             Installed manually or left by a tool â€” the manager does not touch them.",
            self.overwrite_files.len()
        ));
        egui::ScrollArea::vertical()
            .id_salt("overwrite_files")
            .auto_shrink([false, true])
            .max_height(OVERWRITE_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for file in self
                    .overwrite_files
                    .iter()
                    .take(OVERWRITE_VISIBLE_FILE_LIMIT)
                {
                    ui.monospace(file);
                }
                if self.overwrite_files.len() > OVERWRITE_VISIBLE_FILE_LIMIT
                {
                    ui.weak(format!(
                        "{} more not shown",
                        self.overwrite_files.len() - OVERWRITE_VISIBLE_FILE_LIMIT
                    ));
                }
            });
    }
}

