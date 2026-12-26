//! A game that stops responding: a memory dump of it while it is stuck, then its end, so a freeze leaves evidence and the player gets the screen back.

use crate::prelude::{BTreeMap, BTreeSet, Path, PathBuf, log_warn};
use std::time::{Duration, Instant};

/// How long a game's window must stay not responding before it is dumped.
/// Short: a player closes a frozen game within seconds (a GTA San Andreas
/// freeze was closed long before 30 s and left nothing). A brief stall costs
/// at most one dump per process.
#[cfg(not(test))]
pub(super) const HUNG_FOR: Duration = Duration::from_secs(10);
#[cfg(test)]
pub(super) const HUNG_FOR: Duration = Duration::from_secs(3);

/// How long a game may stay not responding before it is ended. A frozen game
/// in exclusive fullscreen holds the screen: Task Manager and every other
/// window stay behind it, and the player could not get out short of signing
/// out, which could not end it either.
#[cfg(not(test))]
pub(super) const ENDED_AFTER: Duration = Duration::from_secs(60);
#[cfg(test)]
pub(super) const ENDED_AFTER: Duration = Duration::from_secs(6);

/// What to do about a game that stopped responding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HangAction
{
    /// Save a memory dump of it while it is stuck.
    Dump,
    /// End it, to give the player the screen back.
    End,
}

/// How often the game's windows are checked.
#[cfg(not(test))]
const CHECK_EVERY: Duration = Duration::from_secs(5);
#[cfg(test)]
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// How many freeze dumps a game's log folder keeps; each can be hundreds of MB.
const DUMPS_KEPT: usize = 3;

/// Which game processes have been seen not responding, since when, and which
/// were already dumped or ended: each once per process.
#[derive(Default)]
pub(super) struct HangTracker
{
    hung_since: BTreeMap<u32, Instant>,
    dumped: BTreeSet<u32>,
    ended: BTreeSet<u32>,
}

impl HangTracker
{
    /// Record one check of a process: a dump once it has been not responding
    /// for [`HUNG_FOR`], then its end once for [`ENDED_AFTER`]. A responding
    /// check, or no window to judge (still starting, closing), starts the
    /// count again.
    pub(super) fn observe(&mut self, pid: u32, hung: Option<bool>, now: Instant) -> Option<HangAction>
    {
        if hung != Some(true)
        {
            self.hung_since.remove(&pid);
            return None;
        }
        let since = *self.hung_since.entry(pid).or_insert(now);
        let stuck_for = now.saturating_duration_since(since);
        if stuck_for >= ENDED_AFTER && self.ended.insert(pid)
        {
            return Some(HangAction::End);
        }
        if stuck_for >= HUNG_FOR && self.dumped.insert(pid)
        {
            return Some(HangAction::Dump);
        }
        return None;
    }

    /// Forget processes that are no longer running.
    pub(super) fn retain(&mut self, running: &[u32])
    {
        self.hung_since.retain(|pid, _| running.contains(pid));
    }
}

/// For the rest of this process's life, watch the game programs running from
/// `game_root` (an environment's included) and save a memory dump of any whose
/// window stays not responding for [`HUNG_FOR`], into the game's log folder.
/// A frozen game otherwise left nothing behind: no crash report, no hang
/// report unless Windows closed it, and a sign-out that could not end it.
pub(crate) fn capture_hung_game(game_root: &Path)
{
    let game_root = game_root.to_path_buf();
    std::thread::spawn(move || {
        let mut tracker = HangTracker::default();
        loop
        {
            std::thread::sleep(CHECK_EVERY);
            let running = super::running_install_programs(&game_root);
            tracker.retain(&running);
            for pid in running
            {
                match tracker.observe(pid, windows_hung(pid), Instant::now())
                {
                    Some(HangAction::Dump) => dump_hung_program(&game_root, pid),
                    Some(HangAction::End) => end_hung_program(pid),
                    None => {}
                }
            }
        }
    });
}

#[cfg(windows)]
fn windows_hung(pid: u32) -> Option<bool>
{
    return super::winproc::program_windows_hung(pid);
}

#[cfg(not(windows))]
fn windows_hung(_pid: u32) -> Option<bool>
{
    return None;
}

fn dump_hung_program(game_root: &Path, pid: u32)
{
    let logs = crate::prelude::state_directory(game_root).join("logs");
    let program = super::program_image_name(pid).unwrap_or_else(|| "game".to_string());
    let name = program.trim_end_matches(".exe").trim_end_matches(".EXE");
    let destination = logs.join(format!("hang-{name}-{pid}-{}.dmp", crate::prelude::unix_now()));
    let written = std::fs::create_dir_all(&logs).map_err(|err| err.to_string()).and_then(|()| write_dump(pid, &destination));
    match written
    {
        Ok(()) =>
        {
            log_warn!(
                "{program} (process {pid}) has not responded for {}s; saved a memory dump of it for diagnosis: {}",
                HUNG_FOR.as_secs(),
                destination.display()
            );
            prune_old_dumps(&logs);
        }
        Err(err) => log_warn!("{program} (process {pid}) has not responded for {}s; its memory dump failed: {err}", HUNG_FOR.as_secs()),
    }
}

#[cfg(windows)]
fn write_dump(pid: u32, destination: &Path) -> Result<(), String>
{
    return super::winproc::write_program_dump(pid, destination);
}

#[cfg(not(windows))]
fn write_dump(_pid: u32, _destination: &Path) -> Result<(), String>
{
    return Err("memory dumps are only written on Windows".to_string());
}

/// Keep the newest [`DUMPS_KEPT`] freeze dumps.
fn prune_old_dumps(logs: &Path)
{
    let Ok(entries) = std::fs::read_dir(logs) else {
        return;
    };
    let mut dumps: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.file_name().map(|name| name.to_string_lossy().to_string()).unwrap_or_default();
            return name.starts_with("hang-") && name.ends_with(".dmp");
        })
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect();
    dumps.sort_by(|left, right| right.0.cmp(&left.0));
    for (_, old) in dumps.into_iter().skip(DUMPS_KEPT)
    {
        let _ = std::fs::remove_file(old);
    }
}

/// End a game that stayed frozen, so the player has the screen back; the
/// launch then cleans up as after any session, keeping the last save.
fn end_hung_program(pid: u32)
{
    let program = super::program_image_name(pid).unwrap_or_else(|| "the game".to_string());
    if terminate(pid)
    {
        log_warn!(
            "{program} (process {pid}) has not responded for {}s; ended it to give the screen back (its memory dump was saved at {}s)",
            ENDED_AFTER.as_secs(),
            HUNG_FOR.as_secs()
        );
    }
    else
    {
        log_warn!("{program} (process {pid}) has not responded for {}s and could not be ended", ENDED_AFTER.as_secs());
    }
}

#[cfg(windows)]
fn terminate(pid: u32) -> bool
{
    return super::winproc::terminate_program(pid);
}

#[cfg(not(windows))]
fn terminate(_pid: u32) -> bool
{
    return false;
}
