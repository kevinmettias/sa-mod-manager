//! Whether the open game runs at this moment, however it was started: from this
//! window, through Steam or by hand.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use crate::workspace::save_editing::running_session::running_game;
use crate::workspace::session_in_play;

/// How long after a look the next one is taken.
const LOOK_AGAIN: Duration = Duration::from_secs(4);

/// The game that runs, and what is known of how it was started.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GameNow
{
    pub(crate) profile: Option<String>,
    pub(crate) started_unix: Option<u64>,
}

impl GameNow
{
    /// What the session that is played says of it. A game that was started
    /// without this program has none.
    fn read(root: &Path) -> Self
    {
        let session = session_in_play(root);
        return Self {
            started_unix: session.as_ref().map(|session| return session.started_unix),
            profile: session.map(|session| return session.profile).filter(|profile| return !profile.is_empty()),
        };
    }
}

/// Looks for the game among the running programs from time to time, off the
/// window's own thread.
#[derive(Default)]
pub(crate) struct GameWatch
{
    root: PathBuf,
    look: u64,
    looked: Option<Instant>,
    now: Option<GameNow>,
    load: PanelLoad<Option<GameNow>>,
}

impl GameWatch
{
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path)
    {
        if self.root != root
        {
            *self = Self { root: root.to_path_buf(), look: self.look.wrapping_add(1), ..Self::default() };
        }
        if let Some(found) = self.load.take_finished()
        {
            self.looked = Some(Instant::now());
            self.now = found.unwrap_or_default();
        }
        if !self.load.is_running() && self.looked.is_some_and(|looked| return looked.elapsed() >= LOOK_AGAIN)
        {
            self.look = self.look.wrapping_add(1);
        }
        // How it was started does not change while it runs, so it is read once.
        let (root, known) = (self.root.clone(), self.now.clone());
        self.load.start_if_behind(context, self.look, move || {
            let is_running = running_game(Some(&root), None).is_some();
            return Ok(is_running.then(|| return known.unwrap_or_else(|| return GameNow::read(&root))));
        });
        context.request_repaint_after(LOOK_AGAIN);
    }

    pub(crate) fn now(&self) -> Option<&GameNow>
    {
        return self.now.as_ref();
    }

    #[cfg(test)]
    pub(crate) fn found(now: GameNow) -> Self
    {
        return Self { now: Some(now), ..Self::default() };
    }
}

impl ManagerWindow
{
    pub(crate) fn is_game_running(&self) -> bool
    {
        // The launcher of Steam is busy from Play on until the game's saves are kept.
        let is_launcher_busy = self.steam_launcher().is_some_and(super::SteamHandoff::is_launcher_busy);
        return self.game_child.is_some() || self.game_watch.now().is_some() || is_launcher_busy;
    }

    pub(crate) fn watch_game(&mut self, context: &egui::Context)
    {
        let root = self.game_root();
        self.game_watch.follow(context, &root);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_game_that_does_not_run_is_looked_for_once_and_not_found()
    {
        let context = egui::Context::default();
        let mut watch = GameWatch::found(GameNow::default());
        let root = std::env::temp_dir().join("no-game-runs-here");
        let started = Instant::now();
        while watch.looked.is_none()
        {
            watch.follow(&context, &root);
            assert!(started.elapsed() < Duration::from_secs(20), "the look never ended");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(watch.now(), None, "what was found of another game is forgotten");
        let look = watch.look;
        watch.follow(&context, &root);
        assert!(watch.look == look && !watch.load.is_running(), "the next look takes its time");
    }
}
