//! A play that was cut off, as Steam's Stop button does, comes to its end as soon as the
//! window sees that the game is gone: what was played is kept, and the saves are in order.
//! Until then the editor would have to take them for the saves of a running game.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use crate::workspace::{CutOffPlay, finish_cut_off_play};

/// How long after a try that came too early the next one is made.
const TRY_AGAIN: Duration = Duration::from_secs(10);

/// When the open game was looked at for such a play.
#[derive(Default)]
pub(crate) struct CutOffWatch
{
    root: PathBuf,
    look: u64,
    was_running: bool,
    again: Option<Instant>,
    load: PanelLoad<CutOffPlay>,
}

impl CutOffWatch
{
    /// Whether it is time for a look: another game is open, the game just ended, or the
    /// last look came too early.
    fn has_reason(&self, root: &std::path::Path, is_running: bool) -> bool
    {
        let is_time = self.again.is_some_and(|again| return Instant::now() >= again);
        return self.look == 0 || self.root != root || (self.was_running && !is_running) || is_time;
    }
}

impl ManagerWindow
{
    pub(super) fn end_cut_off_play(&mut self, context: &egui::Context)
    {
        // A picture of the window changes nothing.
        if self.capture.is_some() || !crate::settings::is_save_auto_recover()
        {
            return;
        }
        let root = self.game_root();
        let is_running = self.is_game_running();
        let is_loading = self.is_game_loading();
        let watch = &mut self.cut_off_watch;
        if !is_loading && !watch.load.is_running() && watch.has_reason(&root, is_running)
        {
            (watch.look, watch.again) = (watch.look.wrapping_add(1), None);
            watch.root.clone_from(&root);
        }
        watch.was_running = is_running;
        let looked_at = watch.root == root;
        let found = watch.load.take_finished();
        if watch.look > 0 && !is_loading
        {
            watch.load.start_if_behind(context, watch.look, move || return finish_cut_off_play(&root).map_err(|err| return err.to_string()));
        }
        match found
        {
            Some(Ok(CutOffPlay::Ended { profile, report })) if looked_at => self.tell_ended_play(&profile, &report),
            Some(Ok(CutOffPlay::StillBusy)) if looked_at =>
            {
                self.cut_off_watch.again = Instant::now().checked_add(TRY_AGAIN);
                context.request_repaint_after(TRY_AGAIN);
            }
            Some(Err(reason)) if looked_at => self.last_error = Some(format!("The last play was cut off, and its saves could not be put in order: {reason}")),
            _ => {}
        }
    }

    fn tell_ended_play(&mut self, profile: &str, report: &crate::workspace::SaveSessionRecovery)
    {
        let name = self.profile_label(profile);
        self.status = if report.finished
        {
            format!("The last play of {name} was cut off. What you did in it is kept, and the saves are in order")
        }
        else
        {
            format!("The last play of {name} was cut off, and waits to be brought to its end: {}", report.notes.join("; "))
        };
        self.save_panel.sessions_checked = false;
        self.saves_changed_on_disk();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::path::Path;

    #[test]
    fn a_look_is_taken_at_the_start_when_the_game_ends_and_for_another_game()
    {
        let mut watch = CutOffWatch::default();
        let root = Path::new("X:/game");
        assert!(watch.has_reason(root, false), "nothing was looked at yet");
        (watch.look, watch.root) = (1, root.to_path_buf());
        assert!(!watch.has_reason(root, false) && !watch.has_reason(root, true));
        watch.was_running = true;
        assert!(!watch.has_reason(root, true), "it is still played");
        assert!(watch.has_reason(root, false), "it ended just now");
        watch.was_running = false;
        assert!(watch.has_reason(Path::new("X:/other"), false));
        watch.again = Some(Instant::now());
        assert!(watch.has_reason(root, false), "the last look came too early");
    }
}
