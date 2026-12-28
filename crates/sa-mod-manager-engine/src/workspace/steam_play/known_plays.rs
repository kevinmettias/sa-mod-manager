//! The times a game was played, from everything that noted them: Steam's log of
//! processes, the log of the Steam launch prompt, the runs of the manager and
//! its save sessions. The same time is in several; the history puts them together.

use sa_mod_manager_foundation::datetime::unix_of_local_stamp;
use sa_mod_manager_steam::process_log::sessions_in_client_logs;
use sa_mod_manager_steam::sessions::sessions_in_prompt_log;
use crate::game_launch::crash_in_words;
use crate::logging::shared_log_directory;
use crate::planning::{RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RunOutcome};
use crate::prelude::{MAX_CONTROL_FILE_BYTES, Path, fs, read_capped, state_directory};
use crate::workspace::{SaveSession, list_sessions};
use crate::workspace::steam::comparable_path;
use super::{PlaySession, SteamFiles, SteamHistory};

/// The log of the launch prompt, the older part first.
const PROMPT_LOGS: [&str; 2] = ["shim.log.1", "shim.log"];

/// The prompt's log is rotated long before this.
const LARGEST_PROMPT_LOG: u64 = 32 * 1024 * 1024;

/// How long before the game a save session can begin: an environment is built
/// in between, which copies a whole game.
const LONGEST_PREPARATION_SECONDS: u64 = 1800;

/// The times that Steam itself saw the game run.
pub(super) fn seen_by_steam(app_id: &str, files: &SteamFiles) -> Vec<PlaySession>
{
    return sessions_in_client_logs(app_id, &files.places(), &unix_of_local_stamp);
}

/// The times that the manager's own records have of the game in one folder.
pub(super) fn noted_by_the_manager(game_root: &Path) -> Vec<PlaySession>
{
    return in_prompt_logs(game_root).into_iter().chain(in_runs(game_root)).collect();
}

fn in_prompt_logs(game_root: &Path) -> Vec<PlaySession>
{
    let Some(directory) = shared_log_directory() else
    {
        return Vec::new();
    };
    let own = comparable_path(&game_root.display().to_string());
    let is_game = |folder: &str| return comparable_path(folder) == own;
    let texts: Vec<String> = PROMPT_LOGS
        .iter()
        .filter_map(|name| return read_capped(&directory.join(name), LARGEST_PROMPT_LOG).ok())
        .collect();
    return sessions_in_prompt_log(&texts.join("\n"), &is_game, &unix_of_local_stamp);
}

/// The runs that `prepare-run --launch` noted, each in a file of its own.
fn in_runs(game_root: &Path) -> Vec<PlaySession>
{
    let Ok(entries) = fs::read_dir(state_directory(game_root).join("outcomes")) else
    {
        return Vec::new();
    };
    return entries
        .flatten()
        .filter_map(|entry| {
            let text = read_capped(&entry.path(), MAX_CONTROL_FILE_BYTES).ok()?;
            let run: RunOutcome = serde_json::from_str(&text).ok()?;
            if run.result == RUN_RESULT_LAUNCH_FAILED
            {
                return None;
            }
            return Some(PlaySession {
                started_unix: run.started_unix,
                ended_unix: run.finished_unix,
                profile: Some(run.profile).filter(|profile| return !profile.is_empty()),
                failed: Some(run.result == RUN_RESULT_GAME_ERROR),
                through_manager: Some(true),
                ..PlaySession::default()
            });
        })
        .collect();
}

/// Say with which profile a play was, where that is not known yet, and whether the
/// game crashed: the last save session that began before it knows. Those are no times
/// of their own: one that was only recovered later ends at the recovery.
pub(super) fn add_save_sessions(history: &mut SteamHistory, game_root: &Path)
{
    let sessions = list_sessions(game_root);
    for play in history.sessions.iter_mut().filter(|play| return play.is_play() && !play.without_mods)
    {
        // Steam's log and this one can be a moment apart.
        let latest = play.started_unix.saturating_add(60);
        let earliest = play.started_unix.saturating_sub(LONGEST_PREPARATION_SECONDS);
        // A game that ended before this play began was another one.
        let is_over = |session: &SaveSession| return session.game.exit_code.is_some() && session.updated_unix < play.started_unix;
        let before = sessions.iter().filter(|session| return (earliest..=latest).contains(&session.started_unix) && !is_over(session));
        if let Some(session) = before.max_by_key(|session| return session.started_unix)
        {
            play.profile.get_or_insert_with(|| return session.profile.clone());
            play.through_manager = Some(true);
            let exit_code = session.game.exit_code.and_then(|code| return i32::try_from(code).ok());
            let has_crashed = exit_code.map(|code| return crash_in_words(code).is_some());
            // The launch can end well although its game did not: this is the code of the game.
            play.failed = has_crashed.filter(|crashed| return *crashed).or(play.failed).or(has_crashed);
        }
    }
}
