//! Waiting for the game a launcher or Steam restart handed the launch off to, and the timings that decide when a launch ended quickly.

use super::{log_info, Duration, Path, Instant};
#[cfg(windows)]
use super::winproc;

/// How long a launch that ended quickly is given for the game it handed off to
/// to appear: Steam restarts a game started outside it, and the Rockstar
/// launcher signs in before it starts the game.
#[cfg(not(test))]
const HANDOFF_GRACE: Duration = Duration::from_secs(45);

#[cfg(test)]
const HANDOFF_GRACE: Duration = Duration::from_secs(3);

/// A launched process that ends sooner than this may have handed the game off;
/// one that ran longer was the game session itself.
#[cfg(not(test))]
const QUICK_EXIT: Duration = Duration::from_secs(90);
#[cfg(test)]
const QUICK_EXIT: Duration = Duration::from_secs(2);

const HANDOFF_POLL: Duration = Duration::from_millis(500);

/// Return once no game program of this install runs. The process a launch
/// started is not always the game: a launcher (`PlayGTAIV.exe`,
/// `PlayGTAV.exe`) starts it and exits, and a game started outside Steam or
/// the Rockstar launcher has them restart it and exits. A run must not be
/// rolled back until the game it handed off to has closed too.
pub(crate) fn wait_for_handed_off_game(game_root: &Path, launched_for: Duration)
{
    let waiting = Instant::now();
    let mut seen = false;
    // unbounded-loop: allow: it waits for a game session the user ends; with no game running it stops after the grace period
    loop
    {
        let running = running_install_programs(game_root);
        if running.is_empty()
        {
            // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
            if seen || launched_for >= QUICK_EXIT || waiting.elapsed() >= HANDOFF_GRACE
            {
                return;
            }
        }
        else if !seen
        {
            seen = true;
            log_info!(
                "the launched process exited but the game runs on (process {}); cleaning up once it closes",
                running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
            );
        }
        std::thread::sleep(HANDOFF_POLL);
    }
}

/// Process ids running one of this install's game executables (by name, then
/// confirmed by the image's full path, so a copy of the game elsewhere does not
/// count). Always empty off Windows.
pub(crate) fn running_install_programs(game_root: &Path) -> Vec<u32>
{
    #[cfg(windows)]
    {
        let names: Vec<String> = crate::constants::game_executable_names()
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        let root = comparable_path(&game_root.canonicalize().unwrap_or_else(|_| game_root.to_path_buf()));
        return winproc::running_programs()
            .into_iter()
            .filter(|(name, _)| names.contains(&name.to_ascii_lowercase()))
            .filter_map(|(_, pid)| {
                let image = comparable_path(&winproc::program_image_path(pid)?);
                return image.starts_with(&format!("{root}\\")).then_some(pid);
            })
            .collect();
    }
    #[cfg(not(windows))]
    return {
        let _ = game_root;
        Vec::new()
    };
}

/// A path as text for prefix comparison: no verbatim prefix, backslashes,
/// lowercase, no trailing separator.
fn comparable_path(path: &Path) -> String
{
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix("\\\\?\\").unwrap_or(&text);
    return text.trim_end_matches('\\').to_ascii_lowercase();
}

/// How long a launch that ended quickly is given for the game it handed off to.
pub(crate) fn handoff_grace() -> Duration
{
    return HANDOFF_GRACE;
}

/// Whether a launched process that ran this long may have handed the game off
/// rather than been the game session itself.
pub(crate) fn is_ended_quickly(launched_for: Duration) -> bool
{
    return launched_for < QUICK_EXIT;
}

/// How long a launch must run to count as the game session itself.
#[cfg(test)]
pub(crate) fn quick_exit_window() -> Duration
{
    return QUICK_EXIT;
}
