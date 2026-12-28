//! Play in a window that the Steam prompt opened: the launcher that Steam ran starts
//! the game, not this window, so that Steam's session ends with the game.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use super::ManagerWindow;
use crate::game_launch::{ask_launcher_to_play, is_play_awaited, is_program_running_as, program_start_ticks};

/// The launcher that opened the window and starts the game for it.
#[derive(Clone, Copy, Debug)]
struct Launcher
{
    pid: u32,
    started: Option<u64>,
}

/// What became of the wish to play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayAsked
{
    /// The launcher starts the game, and the window stays.
    Starts,
    /// The window has to close: the launcher waits for that, and Steam counts the
    /// window as the game.
    ByClosing,
    /// The launcher ended with the game it started. Steam has to run it again.
    LauncherIsGone,
}

#[derive(Clone, Default)]
pub(crate) struct SteamHandoff
{
    /// Set before the window closes for it, and read by `run_ui` after it has.
    is_play_requested: Arc<AtomicBool>,
    launcher: Option<Launcher>,
    /// The game that Steam ran, and that the launcher starts.
    game_root: PathBuf,
}

impl ManagerWindow
{
    /// Whom Play is handed to for the open game. Nobody for another game than the
    /// one Steam was asked for: that one starts from this window.
    pub(crate) fn steam_launcher(&self) -> Option<&SteamHandoff>
    {
        // Paths compare by their parts, so either slash will do.
        let folded = |path: &Path| return PathBuf::from(path.to_string_lossy().to_lowercase());
        let open = folded(&self.game_root());
        return self.steam_handoff.as_ref().filter(|handoff| return folded(&handoff.game_root) == open);
    }
}

impl SteamHandoff
{
    /// Without a launcher the window closes for Play.
    pub(crate) fn to(launcher: Option<u32>, game_root: PathBuf) -> Self
    {
        let launcher = launcher.map(|pid| return Launcher { pid, started: program_start_ticks(pid) });
        return Self { launcher, game_root, ..Self::default() };
    }

    pub(crate) fn ask_to_play(&self) -> PlayAsked
    {
        let Some(launcher) = self.launcher else
        {
            // atomic-ordering: allow one flag, set once and read once after the window has closed
            self.is_play_requested.store(true, Ordering::SeqCst);
            return PlayAsked::ByClosing;
        };
        return if ask_launcher_to_play(launcher.pid) { PlayAsked::Starts } else { PlayAsked::LauncherIsGone };
    }

    pub(crate) fn is_play_requested(&self) -> bool
    {
        // atomic-ordering: allow one flag, set once and read once after the window has closed
        return self.is_play_requested.load(Ordering::SeqCst);
    }

    /// The launcher starts the game, waits for its end, or tidies up after it.
    pub(crate) fn is_launcher_busy(&self) -> bool
    {
        return self.launcher.is_some_and(|launcher| {
            return is_program_running_as(launcher.pid, launcher.started) && !is_play_awaited(launcher.pid);
        });
    }

    pub(crate) fn stays_open(&self) -> bool
    {
        return self.launcher.is_some();
    }
}
