//! Ending the game when the Steam launch that started a managed launch ends, so the launch still cleans up.

use crate::prelude::{Path, log_warn};

/// The environment variable the Steam shim sets to its own process id when it
/// starts `launch-active`. Steam's Stop ends the shim; the game should end
/// with it, but the manager must outlive it to take the run back out of the
/// game folder. A kill-on-close job around the manager ended both, and left
/// the run applied.
pub(crate) const STOP_WITH_PID_VARIABLE: &str = "SA_MOD_MANAGER_STOP_WITH_PID";

/// How often the game is ended again once the shim has gone: a launcher or a
/// Steam restart can start it anew after the first one is ended.
const END_AGAIN_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// When the shim named by [`STOP_WITH_PID_VARIABLE`] exits, end the game this
/// launch started: every process below this one that is not the manager
/// itself (a native, environment or VFS launch's game, or a launcher), and a
/// game running from `game_root` (one Steam restarted). The manager processes
/// then see the game exit and roll the run back as after any session. Runs on
/// a background thread for the rest of this process's life; does nothing
/// when the variable is unset.
pub(crate) fn end_game_when_launcher_exits(game_root: &Path)
{
    let Some(owner) = std::env::var(STOP_WITH_PID_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
    else {
        return;
    };
    end_game_when_exits(owner, game_root, std::process::id());
}

/// The watch itself: once `owner` exits, end the processes below `under` and
/// the game running from `game_root`, again every second.
pub(super) fn end_game_when_exits(owner: u32, game_root: &Path, under: u32)
{
    let game_root = game_root.to_path_buf();
    std::thread::spawn(move || {
        wait_for_exit(owner);
        log_warn!(
            "the Steam launch that started this one (process {owner}) has ended; ending the game so the run is cleaned up"
        );
        loop
        {
            end_game_programs(&game_root, under);
            std::thread::sleep(END_AGAIN_EVERY);
        }
    });
}

#[cfg(windows)]
fn wait_for_exit(pid: u32)
{
    // Not openable means it has already gone.
    let _ = super::winproc::wait_for_program_exit(pid);
}

#[cfg(not(windows))]
fn wait_for_exit(_pid: u32)
{
    // Only the Windows shim sets the variable.
    loop
    {
        std::thread::park();
    }
}

#[cfg(windows)]
fn end_game_programs(game_root: &Path, under: u32)
{
    let manager = std::env::current_exe().ok().map(|path| comparable(&path));
    let mut targets = descendants_of(under, &super::winproc::running_program_parents());
    targets.extend(super::running_install_programs(game_root));
    targets.sort_unstable();
    targets.dedup();
    for pid in targets
    {
        let image = super::winproc::program_image_path(pid).map(|path| comparable(&path));
        if image.is_some() && image == manager
        {
            continue;
        }
        let _ = super::winproc::terminate_program(pid);
    }
}

#[cfg(not(windows))]
fn end_game_programs(_game_root: &Path, _under: u32)
{
}

#[cfg(windows)]
fn comparable(path: &Path) -> String
{
    return path.display().to_string().replace('/', "\\").to_ascii_lowercase();
}

/// Every process below `root` in `(pid, parent pid)` pairs, nearest first.
pub(super) fn descendants_of(root: u32, programs: &[(u32, u32)]) -> Vec<u32>
{
    let mut found: Vec<u32> = Vec::new();
    let mut frontier = vec![root];
    while let Some(parent) = frontier.pop()
    {
        for &(pid, of) in programs
        {
            // A pid can be its own parent's id after reuse; never revisit one.
            if of == parent && pid != root && !found.contains(&pid)
            {
                found.push(pid);
                frontier.push(pid);
            }
        }
    }
    return found;
}

/// Whether the shim named by [`STOP_WITH_PID_VARIABLE`] has exited (Steam's
/// Stop): what this launch prepared is kept, and no game is started. `false`
/// when no shim started this launch.
pub(crate) fn has_launcher_exited() -> bool
{
    return std::env::var(STOP_WITH_PID_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
        .is_some_and(|owner| !super::is_program_running_as(owner, None));
}
