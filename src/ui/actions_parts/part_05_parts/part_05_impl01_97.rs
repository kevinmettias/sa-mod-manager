
impl SanAndreasModUi
{

    /// Import this game's Vortex downloads in the background. The game bucket
    /// is mapped from the adapter; archives stay in Vortex's downloads folder.
    pub(super) fn import_vortex_downloads_now(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "importing Vortex downloads", move || {
            let import_vortex_downloads_value = import_vortex_downloads(
                &game_root,
                &VortexImportOptions::default(),
            );
            TaskResult::VortexImported(import_vortex_downloads_value)
        });
    }
}

