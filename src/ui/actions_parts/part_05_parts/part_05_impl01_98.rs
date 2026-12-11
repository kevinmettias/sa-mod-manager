
impl SanAndreasModUi
{

    /// Re-derive the whole library's local names/descriptions/thumbnails, then
    /// enrich confirmed hosted sources. Runs off the UI thread.
    pub(super) fn refresh_all_display_metadata(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        self.spawn_task(ctx, "refreshing mod names and thumbnails", move || {
            if let Err(err) = backfill_display_metadata(&game_root)
            {
                return TaskResult::DisplayRefreshed(Err(err));
            }
            let refresh_display_metadata_value_2 = refresh_display_metadata(
                &game_root,
                None,
                DisplayRefreshOptions {
                    network: true,
                    require_confirmed: true,
                    force: false,
                },
            );
            TaskResult::DisplayRefreshed(refresh_display_metadata_value_2)
        });
    }
}

