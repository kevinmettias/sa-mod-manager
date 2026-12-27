//! Who had the screen while a game ran: each time the game gains or loses the foreground, or its window is minimized or restored, with the program that took it.
//!
//! A game in exclusive fullscreen pauses, minimizes or loses its graphics
//! device when another window takes the screen, and that can break what it was
//! in the middle of, a cutscene's timing for one. The timeline says whether
//! that happened before a crash. Windows calls in on each change; nothing is
//! polled, so a running game pays nothing for it.

use crate::prelude::{Path, PathBuf, log_debug};
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
mod win_events;

/// How many changes are kept for a crash report; a session has a handful.
const CHANGES_KEPT: usize = 64;

/// What happened to the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FocusKind
{
    /// The program's window became the foreground window.
    Foreground,
    Minimized,
    Restored,
}

/// One change of the screen while a game ran.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FocusChange
{
    pub(crate) unix_ms: u64,
    pub(crate) kind: FocusKind,
    pub(crate) program: String,
    pub(crate) pid: u32,
    /// Whether the program is one of the watched game's.
    pub(crate) game: bool,
}

impl FocusChange
{
    /// One line for a log or a crash report.
    pub(crate) fn describe(&self) -> String
    {
        let who = format!("{} (process {})", self.program, self.pid);
        return match (self.kind, self.game)
        {
            (FocusKind::Foreground, true) => format!("the game took the screen: {who}"),
            (FocusKind::Foreground, false) => format!("{who} took the screen from the game"),
            (FocusKind::Minimized, _) => format!("{who} was minimized"),
            (FocusKind::Restored, _) => format!("{who} was restored"),
        };
    }
}

struct FocusLog
{
    game_root: PathBuf,
    changes: VecDeque<FocusChange>,
    /// Whether the foreground window was the game's at the last change.
    game_had_screen: bool,
}

static WATCH: OnceLock<Mutex<FocusLog>> = OnceLock::new();

/// For the rest of this process's life, record who has the screen while the
/// game programs running from `game_root` (an environment's included) run.
/// The listener starts once per process; a later call only moves the watch to
/// its game, as the window does when the player picks another one.
pub fn watch_game_focus(game_root: &Path)
{
    let mut started = false;
    let watch = WATCH.get_or_init(|| {
        started = true;
        return Mutex::new(FocusLog {
            game_root: game_root.to_path_buf(),
            changes: VecDeque::new(),
            game_had_screen: false,
        });
    });
    if started
    {
        #[cfg(windows)]
        win_events::listen();
        return;
    }
    if let Ok(mut log) = watch.lock()
        && log.game_root != game_root
    {
        log.game_root = game_root.to_path_buf();
        log.game_had_screen = false;
    }
}

/// The changes recorded at or after `unix_ms`, oldest first.
pub(crate) fn focus_changes_since(unix_ms: u64) -> Vec<FocusChange>
{
    let Some(watch) = WATCH.get() else
    {
        return Vec::new();
    };
    let Ok(log) = watch.lock() else
    {
        return Vec::new();
    };
    return log.changes.iter().filter(|change| change.unix_ms >= unix_ms).cloned().collect();
}

/// Record that the window of process `pid` became the foreground window, or
/// was minimized or restored. Only what concerns the game is kept: the game
/// taking the screen, another program taking it from the game, and the game's
/// own windows minimized or restored.
pub(crate) fn observe(kind: FocusKind, pid: u32)
{
    let Some(watch) = WATCH.get() else
    {
        return;
    };
    let game_root = match watch.lock()
    {
        Ok(log) => log.game_root.clone(),
        Err(_) => return,
    };
    // Which programs are the game's is read outside the lock: it walks the
    // running processes.
    let game = super::running_install_programs(&game_root).contains(&pid);
    let Ok(mut log) = watch.lock() else
    {
        return;
    };
    let keep = match kind
    {
        FocusKind::Foreground => game || log.game_had_screen,
        FocusKind::Minimized | FocusKind::Restored => game,
    };
    if kind == FocusKind::Foreground
    {
        log.game_had_screen = game;
    }
    if !keep
    {
        return;
    }
    let change = FocusChange {
        unix_ms: unix_now_ms(),
        kind,
        program: super::program_image_name(pid).unwrap_or_else(|| "an unknown program".to_string()),
        pid,
        game,
    };
    log_debug!("screen: {}", change.describe());
    log.changes.push_back(change);
    while log.changes.len() > CHANGES_KEPT
    {
        log.changes.pop_front();
    }
}

pub(crate) fn unix_now_ms() -> u64
{
    return std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_change_says_who_took_the_screen_from_the_game()
    {
        let change = FocusChange {
            unix_ms: 0,
            kind: FocusKind::Foreground,
            program: "explorer.exe".to_string(),
            pid: 12,
            game: false,
        };
        assert_eq!(change.describe(), "explorer.exe (process 12) took the screen from the game");
        let back = FocusChange { kind: FocusKind::Foreground, program: "Skylark.exe".to_string(), game: true, ..change.clone() };
        assert_eq!(back.describe(), "the game took the screen: Skylark.exe (process 12)");
        let minimized = FocusChange { kind: FocusKind::Minimized, ..back };
        assert_eq!(minimized.describe(), "Skylark.exe (process 12) was minimized");
    }
}
