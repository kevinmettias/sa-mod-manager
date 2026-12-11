
impl SanAndreasModUi
{

    /// Refresh one mod's local + hosted presentation metadata off the UI thread.
    /// Network failures are reported in the task result, never by blocking.
    pub(super) fn refresh_mod_metadata(&mut self, ctx: &egui::Context, mod_id: &str)
    {
        let game_root = self.game_root();
        let ids = vec![mod_id.to_string()];
        self.spawn_task(ctx, "refreshing mod metadata", move || {
            let refresh_display_metadata_value = refresh_display_metadata(
                &game_root,
                Some(&ids),
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: false,
                    force: true,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value)
        });
    }
}

