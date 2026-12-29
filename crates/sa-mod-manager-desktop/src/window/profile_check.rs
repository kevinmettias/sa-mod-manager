//! Whether a profile is finished. To answer that, the whole profile is gone through as
//! before a start, which takes a second or two, so it is done beside the window.

use eframe::egui;
use super::panel_load::PanelLoad;
use crate::prelude::{CompletionGateReport, collect_completion_gate};
use std::path::{Path, PathBuf};

/// The answers for one profile of one game.
#[derive(Default)]
pub(crate) struct ProfileCheck
{
    pub(crate) report: Option<CompletionGateReport>,
    pub(crate) error: Option<String>,
    /// The game and the profile that the answers are for, or will be.
    asked: Option<(PathBuf, String)>,
    load: PanelLoad<CompletionGateReport>,
}

impl ProfileCheck
{
    /// Answer once more: the profile may have changed since.
    pub(crate) fn again(&mut self)
    {
        self.asked = None;
    }

    pub(crate) fn is_running(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Answer for this profile unless that was done. Answers of another one are dropped.
    pub(crate) fn follow(&mut self, context: &egui::Context, game_root: &Path, profile: &str)
    {
        if self.is_asked_for(game_root, profile)
        {
            self.load.abandon();
            let (game_root, profile) = (game_root.to_path_buf(), profile.to_string());
            self.load.start_if_behind(context, 0, move || return collect_completion_gate(&game_root, &profile).map_err(|error| return error.to_string()));
        }
        match self.load.take_finished()
        {
            Some(Ok(report)) => (self.report, self.error) = (Some(report), None),
            Some(Err(error)) => (self.report, self.error) = (None, Some(error)),
            None => {}
        }
    }

    /// Take down whom it is for, and whether it has to be worked out.
    fn is_asked_for(&mut self, game_root: &Path, profile: &str) -> bool
    {
        let wanted = (game_root.to_path_buf(), profile.to_string());
        if self.asked.as_ref() == Some(&wanted)
        {
            return false;
        }
        // While the same profile is gone through again its last answers can be read.
        if self.report.as_ref().is_some_and(|report| return report.profile != wanted.1)
        {
            self.report = None;
        }
        (self.asked, self.error) = (Some(wanted), None);
        return true;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_profile_is_gone_through_once_and_again_when_somebody_asks()
    {
        let mut check = ProfileCheck::default();
        let game = Path::new("X:/a game");
        assert!(check.is_asked_for(game, "main"));
        assert!(!check.is_asked_for(game, "main"), "once is enough");
        check.again();
        assert!(check.is_asked_for(game, "main"));
        assert!(check.is_asked_for(game, "other") && check.is_asked_for(Path::new("X:/another"), "other"));
    }
}
