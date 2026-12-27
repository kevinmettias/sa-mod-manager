//! Refreshing the local and hosted display metadata of one mod or the whole library off the UI thread.

use eframe::egui;
use super::super::super::window::{
    ManagerWindow,
    TaskResult,
};
use super::{are_names_outdated, backfill_display_metadata, refresh_display_metadata, DisplayRefreshOptions};

impl ManagerWindow
{

    /// Re-derive the whole library's local names/descriptions/thumbnails, then
    /// enrich confirmed hosted sources. Runs off the UI thread.
    pub(crate) fn refresh_all_display_metadata(&mut self, ctx: &egui::Context)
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

impl ManagerWindow
{
    /// Find the names and descriptions of a game's mods again when an older
    /// program found them, once for each game that is opened.
    pub(crate) fn renew_outdated_names(&mut self, ctx: &egui::Context)
    {
        let game_root = self.game_root();
        if self.task.is_some() || self.names_checked_for.as_ref() == Some(&game_root)
        {
            return;
        }
        self.names_checked_for = Some(game_root.clone());
        if are_names_outdated(&game_root)
        {
            self.spawn_task(ctx, "reading the names of the mods again", move || {
                return TaskResult::NamesRead(backfill_display_metadata(&game_root));
            });
        }
    }
}

impl ManagerWindow
{

    /// Refresh one mod's local + hosted presentation metadata off the UI thread.
    /// Network failures are reported in the task result, never by blocking.
    pub(crate) fn refresh_mod_metadata(&mut self, ctx: &egui::Context, mod_id: &str)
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
