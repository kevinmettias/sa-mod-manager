
impl SanAndreasModUi
{

    fn mod_details_files_tab(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = &self.mod_info else {
            return;
        };
        match &details.source_root
        {
            Some(root) => {
                ui.weak(format!("Library: {}", root.display()));
            }
            None => {
                ui.weak("Not extracted to the library — file list unavailable.");
            }
        }
        ui.label(format!("{} files", details.files.len()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for file in details.files.iter().take(MAX_LOG_PREVIEW_BYTES)
                {
                    ui.monospace(file);
                }
                if details.files.len() > MAX_LOG_PREVIEW_BYTES
                {
                    ui.weak(format!(
                        "{} more not shown",
                        details.files.len() - MAX_LOG_PREVIEW_BYTES
                    ));
                }
            });
    }
}

