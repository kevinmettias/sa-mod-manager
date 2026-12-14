//! Refreshing the local and hosted display metadata of one mod or the whole library off the UI thread.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::{
    SanAndreasModUi,
    TaskResult,
};
use super::{backfill_display_metadata, refresh_display_metadata, DisplayRefreshOptions};

impl SanAndreasModUi
{

    /// Re-derive the whole library's local names/descriptions/thumbnails, then
    /// enrich confirmed hosted sources. Runs off the UI thread.
    pub(in crate::ui) fn refresh_all_display_metadata(&mut self, ctx: &egui::Context)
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

impl SanAndreasModUi
{

    /// Refresh one mod's local + hosted presentation metadata off the UI thread.
    /// Network failures are reported in the task result, never by blocking.
    pub(in crate::ui) fn refresh_mod_metadata(&mut self, ctx: &egui::Context, mod_id: &str)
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
