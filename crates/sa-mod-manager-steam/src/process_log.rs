//! The times a game ran, from the log in which the Steam client notes every
//! process of a game that it sees start and end. Only the times and the kinds of
//! the programs are taken: the lines also hold paths and command lines, which
//! are nobody's business here.

mod programs;
mod runs;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;
use crate::app::SteamPlaces;
use crate::client_files::read_bytes;
use crate::sessions::PlaySession;
use self::programs::Program;
use self::runs::{SeenProcess, add_part, parts_of};

/// The times one app ran, as Steam's logs have them, the oldest first. `unix_of`
/// turns the local time of a line into seconds since the epoch. No log, no times.
pub fn sessions_in_client_logs(app_id: &str, places: &SteamPlaces<'_>, unix_of: &dyn Fn(&str) -> Option<u64>) -> Vec<PlaySession>
{
    let logs: [PathBuf; 2] = ["gameprocess_log.previous.txt", "gameprocess_log.txt"].map(|name| return places.client.join("logs").join(name));
    let texts: Vec<Vec<u8>> = logs.iter().filter_map(|log| return read_bytes(log).ok().flatten()).collect();
    return sessions_in_process_log(&String::from_utf8_lossy(&texts.concat()), app_id, unix_of);
}

/// The times one app ran, from the text of the log. A time in which first the
/// manager and then the game was open is told as both, one after the other.
pub fn sessions_in_process_log(text: &str, app_id: &str, unix_of: &dyn Fn(&str) -> Option<u64>) -> Vec<PlaySession>
{
    let mut sessions: Vec<PlaySession> = Vec::new();
    // All processes since the last moment without one, in the order of their
    // start, and where in that list those are that still run.
    let mut seen: Vec<SeenProcess> = Vec::new();
    let mut running: BTreeMap<&str, usize> = BTreeMap::new();
    for line in text.lines()
    {
        let Some((stamp, what)) = line.strip_prefix('[').and_then(|line| return line.split_once("] ")) else
        {
            continue;
        };
        // The client itself started: whatever ran before, its end was not seen.
        if what.starts_with("Client version:")
        {
            running.clear();
            seen.clear();
            continue;
        }
        let Some((change, unix)) = process_change(what, app_id).and_then(|change| return Some((change, unix_of(stamp)?))) else
        {
            continue;
        };
        match change
        {
            ProcessChange::Started { process, command } =>
            {
                running.insert(process, seen.len());
                seen.push(SeenProcess { program: Program::of(command), started_unix: unix, ended_unix: unix });
            }
            ProcessChange::Ended { process } =>
            {
                let Some(ended) = running.remove(process).and_then(|place| return seen.get_mut(place)) else
                {
                    continue;
                };
                ended.ended_unix = unix;
                if running.is_empty()
                {
                    for part in parts_of(&seen)
                    {
                        add_part(&mut sessions, part);
                    }
                    seen.clear();
                }
            }
        }
    }
    sessions.retain(PlaySession::is_told);
    return sessions;
}

enum ProcessChange<'a>
{
    Started { process: &'a str, command: &'a str },
    Ended { process: &'a str },
}

/// `AppID <app> adding PID <process> as a tracked process …`, and
/// `… no longer tracking PID <process> …`, which also begins with `Game <app>`.
fn process_change<'a>(what: &'a str, app_id: &str) -> Option<ProcessChange<'a>>
{
    let mut words = what.splitn(3, ' ');
    if !matches!(words.next()?, "AppID" | "Game") || words.next()? != app_id
    {
        return None;
    }
    let rest = words.next()?;
    let number = |text: &'a str| return text.split([' ', ',']).next().filter(|number| return !number.is_empty());
    if let Some(started) = rest.strip_prefix("adding PID ")
    {
        let command = started.split_once(" as a tracked process").map_or("", |(_, command)| return command);
        return number(started).map(|process| return ProcessChange::Started { process, command });
    }
    let (_, process) = rest.split_once("no longer tracking PID ")?;
    return number(process).map(|process| return ProcessChange::Ended { process });
}
