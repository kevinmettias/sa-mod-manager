//! Saving a memory dump of a game that stops responding, so a freeze leaves evidence of what it was stuck on.

use crate::prelude::{BTreeMap, BTreeSet, Path, PathBuf, log_warn};
use std::time::{Duration, Instant};

/// How long a game's window must stay not responding before it is dumped:
/// long enough that a loading screen or a stall does not count.
pub(super) const HUNG_FOR: Duration = Duration::from_secs(30);

/// How often the game's windows are checked.
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// How many freeze dumps a game's log folder keeps; each can be hundreds of MB.
const DUMPS_KEPT: usize = 3;

/// Which game processes have been seen not responding, since when, and which
/// were already dumped: one dump per process per launch.
#[derive(Default)]
pub(super) struct HangTracker
{
    hung_since: BTreeMap<u32, Instant>,
    dumped: BTreeSet<u32>,
}

impl HangTracker
{
    /// Record one check of a process; `true` once it has been not responding
    /// for [`HUNG_FOR`] and has not been dumped yet. A responding check, or no
    /// window to judge (still starting, closing), starts the count again.
    pub(super) fn observe(&mut self, pid: u32, hung: Option<bool>, now: Instant) -> bool
    {
        if hung != Some(true)
        {
            self.hung_since.remove(&pid);
            return false;
        }
        let since = *self.hung_since.entry(pid).or_insert(now);
        if now.saturating_duration_since(since) < HUNG_FOR || self.dumped.contains(&pid)
        {
            return false;
        }
        self.dumped.insert(pid);
        return true;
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
                if tracker.observe(pid, windows_hung(pid), Instant::now())
                {
                    dump_hung_program(&game_root, pid);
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
