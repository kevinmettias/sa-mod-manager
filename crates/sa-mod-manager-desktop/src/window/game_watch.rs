//! Whether the open game runs at this moment, however it was started: from this
//! window, through Steam or by hand.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use super::telemetry::PlayedRun;
use crate::workspace::save_editing::running_session::running_game;
use crate::game_launch::{install_running_since, is_install_minimized};
use crate::prelude::unix_now;
use crate::workspace::session_in_play;

/// How long after a look the next one is taken.
const LOOK_AGAIN: Duration = Duration::from_secs(4);

/// So many seconds can pass between the begin of a run and the start of its game: the
/// files of many mods are copied before.
const PREPARED_WITHIN: u64 = 15 * 60;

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
    /// without this program has none, but Windows knows since when it runs.
    fn read(root: &Path) -> Self
    {
        let session = session_in_play(root);
        return Self {
            started_unix: session.as_ref().map(|session| return session.started_unix).or_else(|| return install_running_since(root)),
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
    /// Since when its program runs, where Windows says so.
    running_since: Option<u64>,
    /// All it shows is in the taskbar.
    is_minimized: bool,
    is_for_picture: bool,
    load: PanelLoad<Option<FoundGame>>,
}

/// What a look for the game found.
struct FoundGame
{
    since: Option<u64>,
    now: GameNow,
    is_minimized: bool,
}

impl GameWatch
{
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path)
    {
        if self.is_for_picture
        {
            return;
        }
        if self.root != root
        {
            *self = Self { root: root.to_path_buf(), look: self.look.wrapping_add(1), ..Self::default() };
        }
        if let Some(found) = self.load.take_finished()
        {
            self.looked = Some(Instant::now());
            let found = found.unwrap_or_default();
            self.is_minimized = found.as_ref().is_some_and(|found| return found.is_minimized);
            self.running_since = found.as_ref().and_then(|found| return found.since);
            self.now = found.map(|found| return found.now);
        }
        if !self.load.is_running() && self.looked.is_some_and(|looked| return looked.elapsed() >= LOOK_AGAIN)
        {
            self.look = self.look.wrapping_add(1);
        }
        // How it was started does not change while it runs, so it is read once. No look is
        // taken while the window is minimised: it can be another run by now.
        let (root, known, known_since) = (self.root.clone(), self.now.clone(), self.running_since);
        self.load.start_if_behind(context, self.look, move || {
            let since = install_running_since(&root);
            let is_running = since.is_some() || running_game(Some(&root), None).is_some();
            let known = known.filter(|_| return since == known_since);
            return Ok(is_running.then(|| {
                let now = known.unwrap_or_else(|| return GameNow::read(&root));
                return FoundGame { since, now, is_minimized: is_install_minimized(&root) };
            }));
        });
        context.request_repaint_after(LOOK_AGAIN);
    }

    pub(crate) fn now(&self) -> Option<&GameNow>
    {
        return self.now.as_ref();
    }

    /// Whether the game runs and has left the screen.
    pub(crate) fn is_minimized(&self) -> bool
    {
        return self.now.is_some() && self.is_minimized;
    }

    /// As if a game ran and had left the screen, for a picture of the window.
    pub(crate) fn show_as_minimized(&mut self)
    {
        (self.is_for_picture, self.is_minimized, self.now) = (true, true, Some(GameNow::default()));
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

    /// The run whose game is played at this moment: the last one, when nothing says that
    /// it is over and the game started right after it began.
    pub(crate) fn run_in_play(&self) -> Option<PlayedRun>
    {
        let started = self.game_watch.now()?.started_unix?;
        let last = self.telemetry.runs.last()?;
        let is_over = last.lasted.is_some() || last.has_failed;
        if is_over || last.created_unix.abs_diff(started) > PREPARED_WITHIN
        {
            return None;
        }
        return Some(PlayedRun {
            lasted: Some(unix_now().saturating_sub(started)),
            told: "Playing now".to_string(),
            is_now: true,
            ..last.clone()
        });
    }

    /// Every run, the one that is played now with its length so far.
    pub(crate) fn runs_until_now(&self) -> Vec<PlayedRun>
    {
        let mut runs = self.telemetry.runs.clone();
        if let Some((last, playing)) = runs.last_mut().zip(self.run_in_play())
        {
            *last = playing;
        }
        return runs;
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
    fn the_run_that_is_played_now_is_the_last_one_with_an_open_end()
    {
        let root = crate::test_support::test_fixture_root("run-in-play");
        std::fs::create_dir_all(&root).expect("create the game folder");
        let mut window = ManagerWindow::new(root.clone(), crate::preferences::UiPreferences::default());
        let started = unix_now() - 600;
        let run = |created_unix: u64, lasted: Option<u64>| {
            return PlayedRun { created_unix, profile: "Night".to_string(), lasted, has_failed: false, told: String::new(), is_now: false };
        };
        window.telemetry.runs = vec![run(started - 9000, Some(60)), run(started - 40, None)];
        assert!(window.run_in_play().is_none(), "no game runs");
        window.game_watch = GameWatch::found(GameNow { profile: None, started_unix: Some(started) });
        let playing = window.run_in_play().expect("it began right before the game");
        assert!(playing.is_now && playing.lasted.is_some_and(|lasted| return (600..660).contains(&lasted)), "{:?}", playing.lasted);
        let lengths: Vec<bool> = window.runs_until_now().iter().map(|run| return run.is_now).collect();
        assert_eq!(lengths, [false, true]);
        window.telemetry.runs = vec![run(started - 9000, None)];
        assert!(window.run_in_play().is_none(), "that one was cut off long before");
        window.telemetry.runs = vec![run(started - 40, Some(60))];
        assert!(window.run_in_play().is_none(), "that one is over");
        std::fs::remove_dir_all(&root).expect("remove the game folder");
    }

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
