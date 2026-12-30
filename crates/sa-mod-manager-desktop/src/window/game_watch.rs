//! Whether the open game runs at this moment, however it was started: from this
//! window, through Steam or by hand.

use std::path::{Path, PathBuf};
use std::time::Duration;
use eframe::egui;
use super::ManagerWindow;
use super::lookout::Lookout;
use super::telemetry::PlayedRun;
use crate::workspace::save_editing::running_session::running_game;
use crate::game_launch::{bring_install_to_front, install_running_since, is_install_minimized};
use crate::prelude::unix_now;
use crate::workspace::session_in_play;

/// How long after a look the next one is taken.
const LOOK_AGAIN: Duration = Duration::from_secs(4);

/// So many seconds can pass between the begin of a run and the start of its game: the
/// files of many mods are copied before.
const PREPARED_WITHIN: u64 = 15 * 60;

/// How long after a game starts it is still loading, and the disk and the processor are
/// its own: what reads many files, such as the doctor or the content scan, waits until then.
const STARTUP_SECONDS: u64 = 20;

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

/// What a look for the game found.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FoundGame
{
    /// Since when its program runs, where Windows says so.
    since: Option<u64>,
    now: GameNow,
    /// All it shows is in the taskbar.
    is_minimized: bool,
}

/// Look for the game among the running programs. `before` is what the last look found.
fn look_for_game(root: &Path, before: Option<&FoundGame>) -> Option<FoundGame>
{
    let since = install_running_since(root);
    if since.is_none() && running_game(Some(root), None).is_none()
    {
        return None;
    }
    // How it was started does not change while it runs, so it is read once.
    let known = before.filter(|before| return before.since == since).map(|before| return before.now.clone());
    let now = known.unwrap_or_else(|| return GameNow::read(root));
    return Some(FoundGame { since, now, is_minimized: is_install_minimized(root) });
}

/// Knows whether the game runs. It is looked for off the window's own thread.
#[derive(Default)]
pub(crate) struct GameWatch
{
    root: PathBuf,
    found: Option<FoundGame>,
    is_for_picture: bool,
    lookout: Option<Lookout<Option<FoundGame>>>,
}

impl GameWatch
{
    pub(crate) fn follow(&mut self, context: &egui::Context, root: &Path)
    {
        if self.is_for_picture
        {
            return;
        }
        let Some(lookout) = self.lookout.as_ref().filter(|_| return self.root == root) else
        {
            let (mut before, watched) = (None, root.to_path_buf());
            let lookout = Lookout::start(context, LOOK_AGAIN, move || {
                let found = look_for_game(&watched, before.as_ref());
                return (found != before).then(|| {
                    before.clone_from(&found);
                    return found;
                });
            });
            *self = Self { root: root.to_path_buf(), lookout: Some(lookout), ..Self::default() };
            return;
        };
        if let Some(found) = lookout.news().last()
        {
            self.found = found;
        }
    }

    pub(crate) fn now(&self) -> Option<&GameNow>
    {
        return self.found.as_ref().map(|found| return &found.now);
    }

    /// Whether the game runs and has left the screen.
    pub(crate) fn is_minimized(&self) -> bool
    {
        return self.found.as_ref().is_some_and(|found| return found.is_minimized);
    }

    /// As if a game ran and had left the screen, for a picture of the window.
    pub(crate) fn show_as_minimized(&mut self)
    {
        self.is_for_picture = true;
        self.found = Some(FoundGame { since: None, now: GameNow::default(), is_minimized: true });
    }

    #[cfg(test)]
    pub(crate) fn found(now: GameNow) -> Self
    {
        return Self { found: Some(FoundGame { since: None, now, is_minimized: false }), ..Self::default() };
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

    /// Whether a game runs but has only just started, or its launcher is starting it: then
    /// the work that reads many files lets the game load first.
    pub(crate) fn is_game_loading(&self) -> bool
    {
        if !self.is_game_running()
        {
            return false;
        }
        let Some(now) = self.game_watch.now() else
        {
            // The launcher is busy and the game's program is not seen yet: it is starting.
            return true;
        };
        return now.started_unix.is_some_and(|started| return unix_now().saturating_sub(started) < STARTUP_SECONDS);
    }

    /// Give the screen back to the running game.
    pub(crate) fn go_back_to_game(&mut self)
    {
        if !bring_install_to_front(&self.game_root())
        {
            self.status = "The game shows no window yet".to_string();
        }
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
    fn what_was_found_of_another_game_is_forgotten_at_once()
    {
        let mut watch = GameWatch::found(GameNow::default());
        let root = std::env::temp_dir().join("no-game-runs-here");
        watch.follow(&egui::Context::default(), &root);
        assert_eq!(watch.now(), None);
        assert_eq!(look_for_game(&root, None), None);
    }
}
