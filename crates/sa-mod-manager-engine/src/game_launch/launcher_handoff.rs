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

/// A game program that plays the game itself (no launcher in front of it)
/// hands off only when Steam restarts it, seconds after it starts; one that
/// ran longer than this was the play session. A 30-second session that waited
/// out the launcher window instead kept Steam showing the game as running
/// after it closed, and the player stopped it before its saves were put back.
#[cfg(not(test))]
const DIRECT_GAME_QUICK_EXIT: Duration = Duration::from_secs(15);
#[cfg(test)]
const DIRECT_GAME_QUICK_EXIT: Duration = Duration::from_secs(1);

const HANDOFF_POLL: Duration = Duration::from_millis(500);

/// How long a store launcher started by the launch may hold it before the game
/// appears: its sign-in, an update, or a dialog waiting on the player. The
/// 45-second grace ended a GTA IV session while the Rockstar launcher showed a
/// cloud-save conflict; the session put the saves back under it, and the game
/// the launcher started after it ran outside the session.
#[cfg(not(test))]
const LAUNCHER_HOLD_LIMIT: Duration = Duration::from_secs(15 * 60);
#[cfg(test)]
const LAUNCHER_HOLD_LIMIT: Duration = Duration::from_secs(4);

/// How long to wait after the game closes for the store launcher started by
/// this launch to finish its cloud-save sync and exit. A save session must not
/// capture or normalise the save folder while the launcher is still swapping
/// the synced saves into it.
#[cfg(not(test))]
const LAUNCHER_SETTLE_LIMIT: Duration = Duration::from_secs(20);
#[cfg(test)]
const LAUNCHER_SETTLE_LIMIT: Duration = Duration::from_secs(1);

/// How long a launched program must run to count as the play session itself:
/// short for a program that is the game, long for a launcher or a program that
/// hands off to one, and long when the program is not known.
#[cfg(test)]
pub(crate) fn quick_exit_for(program: Option<&str>) -> Duration
{
    let direct = program.is_some_and(is_direct_game_program);
    return if direct { DIRECT_GAME_QUICK_EXIT } else { QUICK_EXIT };
}

#[cfg(test)]
fn is_direct_game_program(name: &str) -> bool
{
    use crate::capabilities::package_store::{PackageOutcome, load_packages, platform_package_roots};
    let Ok(roots) = platform_package_roots() else
    {
        return false;
    };
    let Ok(packages) = load_packages(&roots) else
    {
        return false;
    };
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if let Some(spec) = package.launch.as_ref()
            && spec.direct_programs.iter().any(|direct| direct.eq_ignore_ascii_case(name))
        {
            return true;
        }
    }
    return false;
}

fn quick_exit_for_install(game_root: &Path, program: Option<&str>) -> Duration
{
    let package_direct = program.is_some_and(|name| {
        crate::game::GameContext::resolve(game_root)
            .launch_spec()
            .is_some_and(|spec| {
                spec.direct_programs
                    .iter()
                    .any(|direct| direct.eq_ignore_ascii_case(name))
            })
    });
    if package_direct
    {
        return DIRECT_GAME_QUICK_EXIT;
    }
    return QUICK_EXIT;
}

/// Return once no game program of this install runs. The process a launch
/// started is not always the game: a launcher (`PlayGTAIV.exe`,
/// `PlayGTAV.exe`) starts it and exits, and a game started outside Steam or
/// the Rockstar launcher has them restart it and exits. A run must not be
/// rolled back until the game it handed off to has closed too. `program` is
/// the file name of the program the launch waited on, when it is known.
pub fn wait_for_handed_off_game(game_root: &Path, launched_for: Duration, program: Option<&str>)
{
    let waiting = Instant::now();
    let launched_unix = crate::prelude::unix_now().saturating_sub(launched_for.as_secs());
    let mut seen = false;
    let mut held = false;
    // When the game was last seen to start, while it runs; whether a game ran
    // long enough to be the play session; when the game was last gone.
    let mut seen_since: Option<Instant> = None;
    let mut played = false;
    let mut idle_since = Instant::now();
    // The launch package declares which games hand off to a store launcher and
    // which launcher programs those are.
    let launch_context = crate::game::GameContext::resolve(game_root);
    let launch_spec = launch_context.launch_spec();
    let platform_launcher_games: Vec<String> = launch_spec
        .as_ref()
        .map(|spec| spec.platform_launcher_games.clone())
        .unwrap_or_default();
    let platform_launchers: Vec<(String, String)> = launch_spec
        .as_ref()
        .map(|spec| {
            spec.platform_launchers
                .iter()
                .map(|launcher| (launcher.program.clone(), launcher.folder.clone()))
                .collect()
        })
        .unwrap_or_default();
    // Only a game that hands itself to a store launcher waits on one.
    let uses_platform_launcher = program.is_some_and(|name| {
        platform_launcher_games
            .iter()
            .any(|game| game.eq_ignore_ascii_case(name))
    });
    let quick_exit = quick_exit_for_install(game_root, program);
    let is_nothing_running = running_install_programs(game_root).is_empty();
    if launched_for < quick_exit && is_nothing_running
    {
        log_info!(
            "{} exited after {}s; waiting up to {}s in case it handed the game to a launcher or Steam restarts it",
            program.unwrap_or("the launched program"),
            launched_for.as_secs(),
            HANDOFF_GRACE.as_secs()
        );
    }
    // unbounded-loop: allow: it waits for a game session the user ends; with no game running it stops after the grace period
    loop
    {
        let running = running_install_programs(game_root);
        if running.is_empty()
        {
            // A game seen only briefly was a step of the hand-off (the store
            // launcher starts the game, which restarts itself), not the play
            // session: the session ended there at 40 seconds while the
            // Rockstar launcher was still bringing the game up, and put the
            // saves back before it loaded them.
            if let Some(since) = seen_since.take()
            {
                played = played || since.elapsed() >= quick_exit;
                idle_since = Instant::now();
            }
            if played
            {
                if uses_platform_launcher
                {
                    wait_for_platform_launcher_settle(launched_unix, &platform_launchers);
                }
                return;
            }
            // A store launcher this launch started still holds the hand-off.
            if uses_platform_launcher
                && idle_since.elapsed() < LAUNCHER_HOLD_LIMIT
                && is_platform_launcher_running_since(launched_unix, &platform_launchers)
            {
                if !held
                {
                    held = true;
                    log_info!(
                        "the game's store launcher is still open (signing in, updating or waiting on a dialog); waiting up to {}s for the game",
                        LAUNCHER_HOLD_LIMIT.as_secs()
                    );
                }
            }
            // condition-shape: allow: the operands enumerate the ways this wait or claim ends; that enumeration is the definition of the case, and a predicate name would restate it
            else if seen || launched_for >= quick_exit || waiting.elapsed() >= HANDOFF_GRACE
            {
                return;
            }
        }
        else
        {
            if seen_since.is_none()
            {
                seen_since = Some(Instant::now());
            }
            if !seen
            {
                seen = true;
                log_info!(
                    "the launched process exited but the game runs on (process {}); cleaning up once it closes",
                    running.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")
                );
            }
            // Block on the game itself until it exits, rather than list every
            // process twice a second for the whole session: that polling cost
            // about 2% of a core for as long as the game ran.
            // One that cannot be opened is polled instead.
            if !running.into_iter().all(wait_for_exit)
            {
                std::thread::sleep(HANDOFF_POLL);
            }
            continue;
        }
        std::thread::sleep(HANDOFF_POLL);
    }
}

/// Wait for the store launcher that started for this launch to finish syncing
/// cloud saves and exit, so the session ends on the saves the launcher left in
/// the folder. Bounded: a launcher the player keeps open must not hold the
/// session forever.
fn wait_for_platform_launcher_settle(launched_unix: u64, launchers: &[(String, String)])
{
    let Some(deadline) = Instant::now().checked_add(LAUNCHER_SETTLE_LIMIT) else
    {
        return;
    };
    let mut announced = false;
    while Instant::now() < deadline && is_platform_launcher_running_since(launched_unix, launchers)
    {
        if !announced
        {
            announced = true;
            log_info!("the game closed; waiting for the store launcher to finish its cloud-save sync");
        }
        std::thread::sleep(HANDOFF_POLL);
    }
}

/// Process ids running one of this install's game executables (by name, then
/// confirmed by the image's full path, so a copy of the game elsewhere does not
/// count). Always empty off Windows.
pub fn running_install_programs(game_root: &Path) -> Vec<u32>
{
    #[cfg(windows)]
    {
        let names: Vec<String> = crate::declared_names::all_game_executable_names();
        let root = comparable_path(game_root);
        return winproc::running_programs()
            .into_iter()
            .filter(|(name, _)| names.contains(&name.to_ascii_lowercase()))
            .filter_map(|(_, pid)| {
                let image = comparable_path(&winproc::program_image_path(pid)?);
                return image.starts_with(&format!("{root}\\")).then_some(pid);
            })
            // An exited game still held open by something is no longer running.
            .filter(|pid| winproc::program_start_ticks(*pid).is_some())
            .collect();
    }
    #[cfg(not(windows))]
    return {
        let _ = game_root;
        Vec::new()
    };
}

/// Since when this install runs, in seconds since the Unix epoch, however it was
/// started. `None` while none of its programs runs.
pub fn install_running_since(game_root: &Path) -> Option<u64>
{
    let started = running_install_programs(game_root).into_iter().filter_map(super::program_start_ticks);
    return started.map(unix_from_file_time).min();
}

/// A path as text for comparison: resolved while it exists, no verbatim prefix,
/// backslashes, lowercase, no trailing separator. Windows reports a program
/// under the path it was started by, which can hold short names (`GRANDT~1`),
/// so both sides of a comparison are resolved.
#[cfg(windows)]
pub(super) fn comparable_path(path: &Path) -> String
{
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let text = resolved.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix("\\\\?\\").unwrap_or(&text);
    return text.trim_end_matches('\\').to_ascii_lowercase();
}

/// Whether a file is somewhere in a folder, however the two paths are written.
pub(crate) fn is_in_folder(file: &Path, folder: &Path) -> bool
{
    #[cfg(windows)]
    return comparable_path(file).starts_with(&format!("{}\\", comparable_path(folder)));
    #[cfg(not(windows))]
    return file.starts_with(folder);
}

/// How long a launch that ended quickly is given for the game it handed off to.
pub fn handoff_grace() -> Duration
{
    return HANDOFF_GRACE;
}

/// Whether a launched process that ran this long may have handed the game off
/// rather than been the game session itself.
pub fn is_ended_quickly(launched_for: Duration) -> bool
{
    return launched_for < QUICK_EXIT;
}

/// How long a launch must run to count as the game session itself.
#[cfg(test)]
pub(crate) fn quick_exit_window() -> Duration
{
    return QUICK_EXIT;
}

/// Whether a store launcher (declared by the package's launch policy) started
/// at or after `since_unix` is running. One already open before the launch
/// (left in the tray by another game) does not hold it. Always `false` off
/// Windows.
pub(crate) fn is_platform_launcher_running_since(
    since_unix: u64,
    launchers: &[(String, String)],
) -> bool
{
    #[cfg(windows)]
    {
        return winproc::running_programs().into_iter().any(|(name, pid)| {
            let name = name.to_ascii_lowercase();
            let Some((_, folder)) = launchers
                .iter()
                .find(|(program, _)| program.eq_ignore_ascii_case(&name))
            else
            {
                return false;
            };
            let in_folder = winproc::program_image_path(pid)
                .is_some_and(|image| comparable_path(&image).contains(folder));
            let started = super::program_start_ticks(pid).map(unix_from_file_time);
            return in_folder && started.is_some_and(|started| started >= since_unix);
        });
    }
    #[cfg(not(windows))]
    return {
        let _ = (since_unix, launchers);
        false
    };
}

/// Whether a program ended by crashing: Windows reports a crash as an
/// NTSTATUS error code (`0xC0000005` access violation, `0xC0000409` stack
/// buffer overrun, `0xCFFFFFFF` ended as not responding), never a hand-off.
pub fn is_crash_exit(status: std::process::ExitStatus) -> bool
{
    /// The NTSTATUS severity bits of an error.
    const NT_ERROR: u32 = 0xC000_0000;
    return status
        .code()
        .is_some_and(|code| u32::from_ne_bytes(code.to_ne_bytes()) >= NT_ERROR);
}

/// Seconds between 1601-01-01 (the Windows file-time epoch) and 1970-01-01.
const FILE_TIME_EPOCH_OFFSET_SECS: u64 = 11_644_473_600;
/// File-time ticks (100 ns) per second.
const FILE_TIME_TICKS_PER_SEC: u64 = 10_000_000;

/// A Windows file time as unix seconds.
pub(super) fn unix_from_file_time(ticks: u64) -> u64
{
    return (ticks / FILE_TIME_TICKS_PER_SEC).saturating_sub(FILE_TIME_EPOCH_OFFSET_SECS);
}

/// Block until the program exits; `false` when it could not be waited on.
#[cfg(windows)]
fn wait_for_exit(pid: u32) -> bool
{
    return winproc::wait_for_program_exit(pid);
}

#[cfg(not(windows))]
fn wait_for_exit(_pid: u32) -> bool
{
    return false;
}
