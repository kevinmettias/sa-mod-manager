//! What the window drops when another game folder or profile is opened: what it
//! read from the one before, and what was allowed there.

use super::{LaunchSaveSet, ManagerWindow, SaveEditorState};

impl ManagerWindow
{
    /// Point the panels at the open game folder and profile, dropping what they
    /// show for another one.
    pub(crate) fn follow_open_game(&mut self)
    {
        if self.stays_with_the_open_game()
        {
            return;
        }
        let game_root = self.game_root();
        let rested = self.map_panel.pins.write_rested();
        self.report_unkept(rested);
        let is_same_game = self.save_source.is_open_for(&game_root);
        if !self.save_source.open_for(&game_root, &self.selected_profile)
        {
            return;
        }
        let kept = self.map_panel.pins.flush();
        self.report_unkept(kept);
        let view = self.view_now();
        self.completion.open_game(&game_root);
        self.map_panel.close_game();
        self.show_view_of(&game_root, view);
        self.save_panel.policy = None;
        self.save_panel.newest = None;
        self.forget_other_profile();
        if !is_same_game
        {
            self.forget_other_game();
        }
    }

    /// Drop what was found out about the profile before, and what was allowed
    /// for it alone.
    fn forget_other_profile(&mut self)
    {
        self.save_panel.launch = LaunchSaveSet::Default;
        self.launch.started_with = LaunchSaveSet::Default;
        self.save_panel.force_restore = false;
        self.force_preflight = false;
        // Edits that are not saved stay with the save they are for.
        if self.save_editor.edits.is_empty() && !self.save_editor.open
        {
            self.save_editor = SaveEditorState::default();
        }
        self.completion_gate = None;
        self.summaries.preflight = None;
        self.summaries.run_plan = None;
        self.summaries.environment_verify = None;
        self.summaries.reconstruction = None;
    }

    /// Drop the lists read from the game before. They name trash, backups and
    /// updates of that game, and their buttons act on the open one.
    fn forget_other_game(&mut self)
    {
        self.trash_batches.clear();
        self.trash_checked = false;
        self.force_trash_restore = false;
        self.state_backups.clear();
        self.state_backups_checked = false;
        self.state_backup_selected.clear();
        self.save_panel.sessions.clear();
        self.save_panel.sessions_checked = false;
        self.save_panel.detail = None;
        self.save_panel.diff_from = None;
        self.save_panel.diff_to = None;
        self.save_panel.diff_report = None;
        self.update.status = None;
        self.update.last_batch = None;
        self.update.batches.clear();
        self.adopt_report = None;
        self.bootstrap_report = None;
        self.mod_root_edits.clear();
        self.vfs_accept_writes = false;
        self.summaries.baseline = None;
        self.summaries.steam_intercept = None;
        // The game that was open may have been played since the shelf was read.
        self.shelf.read_again();
    }

    /// The save set chosen for one launch is used up: the next one asks for the
    /// usual saves again.
    pub(crate) fn use_launch_choice(&mut self)
    {
        self.launch.started_with = std::mem::take(&mut self.save_panel.launch);
    }

    /// A launch that did not come to a game: choose its save set again, unless
    /// another one was chosen since.
    pub(crate) fn give_launch_choice_back(&mut self)
    {
        let chosen = std::mem::take(&mut self.launch.started_with);
        if self.save_panel.launch == LaunchSaveSet::Default
        {
            self.save_panel.launch = chosen;
        }
    }
}

#[cfg(test)]
mod tests;
