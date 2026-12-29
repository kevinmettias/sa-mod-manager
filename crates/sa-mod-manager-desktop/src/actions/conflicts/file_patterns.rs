//! Files with a fixed winner and the profile's ignore and skip patterns: adding, removing and showing them.

use super::super::super::window::ManagerWindow;
use super::{set_profile_winner, set_profile_ignore_file, ProfileModActivation, set_profile_skip_file};

impl ManagerWindow
{

    /// Record the new per-file winner and refresh the list.
    pub(in crate::actions) fn show_winner_set(&mut self, profile: &str, pattern: &str, winner: &str)
    {
        self.inputs.winner_pattern.clear();
        self.inputs.winner_mod.clear();
        self.last_error = None;
        self.status = format!("{profile}: winner {pattern} = {winner}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Show that a per-file winner was cleared.
    pub(in crate::actions) fn show_winner_cleared(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: winner cleared for {pattern}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Show a newly ignored pattern and refresh the list.
    pub(in crate::actions) fn show_ignore_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.ignore_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: ignore {pattern}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Show that an ignore pattern was removed.
    pub(in crate::actions) fn show_ignore_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer ignore {pattern}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Show a newly skipped pattern and refresh the list.
    pub(in crate::actions) fn show_skip_added(&mut self, profile: &str, pattern: &str)
    {
        self.inputs.skip_pattern.clear();
        self.last_error = None;
        self.status = format!("{profile}: skip {pattern}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Show that a skip pattern was removed.
    pub(in crate::actions) fn show_skip_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer skip {pattern}");
        self.refresh();

    }
}

impl ManagerWindow
{

    /// Run the same review/compat preflight as the CLI and show the result.
    pub(crate) fn add_file_winner(&mut self)
    {
        let pattern = self.inputs.winner_pattern.trim().to_string();
        let winner = self.inputs.winner_mod.trim().to_string();
        if pattern.is_empty() || winner.is_empty()
        {
            self.status = "enter both a destination pattern and a winning mod id".to_string();
            return;
        }
        self.set_file_winner(&pattern, &winner);
    }

    /// Let the mod `winner` bring the files that `pattern` names.
    pub(crate) fn set_file_winner(&mut self, pattern: &str, winner: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, pattern, Some(winner))
        {
            Ok(())=> self.show_winner_set(&profile, pattern, winner),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn remove_file_winner(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, pattern, None)
        {
            Ok(())=> self.show_winner_cleared(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn add_ignore_pattern(&mut self)
    {
        let pattern = self.inputs.ignore_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to ignore".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_ignore_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn remove_ignore_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_ignore_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn add_skip_pattern(&mut self)
    {
        let pattern = self.inputs.skip_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to skip".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_skip_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn remove_skip_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_skip_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}
