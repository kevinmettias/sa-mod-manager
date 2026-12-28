//! One time that Steam counts as play, from the first process of a game to the
//! last one gone, and its parts: with the game, and with only the manager.

use crate::sessions::{FEWEST_SECONDS, PlaySession, WhatRan};
use super::programs::Program;

/// A game can start as one program after another, with a moment in between.
const SECONDS_BETWEEN_PROGRAMS: u64 = 120;

/// One process that Steam saw.
#[derive(Clone, Copy, Debug)]
pub(super) struct SeenProcess
{
    pub(super) program: Program,
    pub(super) started_unix: u64,
    pub(super) ended_unix: u64,
}

/// The parts of one time, whose processes are in the order of their start.
pub(super) fn parts_of(processes: &[SeenProcess]) -> Vec<PlaySession>
{
    let Some(first) = processes.first() else
    {
        return Vec::new();
    };
    let ended_unix = processes.iter().map(|process| return process.ended_unix).max().unwrap_or(first.ended_unix);
    let whole = PlaySession { started_unix: first.started_unix, ended_unix, seen_by_steam: true, ..PlaySession::default() };
    if !processes.iter().any(|process| return process.program.is_of_the_manager())
    {
        // Steam starts the prompt first of all, so a first program that can be
        // read says that it was not there.
        return vec![PlaySession { through_manager: (first.program != Program::Unreadable).then_some(false), ..whole }];
    }
    let whole = PlaySession { through_manager: Some(true), ..whole };
    let games = times_of_the_game(processes);
    let mut parts = Vec::new();
    let mut from = whole.started_unix;
    for (started_unix, ended_unix) in games
    {
        parts.extend(without_game(processes, &whole, (from, started_unix)));
        parts.push(PlaySession { started_unix, ended_unix, ..whole.clone() });
        from = ended_unix;
    }
    parts.extend(without_game(processes, &whole, (from, whole.ended_unix)));
    return parts;
}

/// When the game ran in a time that began with the manager.
fn times_of_the_game(processes: &[SeenProcess]) -> Vec<(u64, u64)>
{
    let mut is_starting = false;
    let mut times: Vec<(u64, u64)> = Vec::new();
    for process in processes
    {
        // Before the game was asked for, a program can be anything that the
        // manager's window opened. After that, all belongs to the game.
        let is_of_the_game = match process.program
        {
            Program::ManagerLaunch =>
            {
                is_starting = true;
                false
            }
            Program::Manager | Program::ManagerWindow => false,
            Program::FromTheLibrary | Program::Unreadable => true,
            Program::Other => is_starting,
        };
        if !is_of_the_game
        {
            continue;
        }
        is_starting = true;
        match times.last_mut()
        {
            Some((_, until)) if process.started_unix <= until.saturating_add(SECONDS_BETWEEN_PROGRAMS) => *until = (*until).max(process.ended_unix),
            _ => times.push((process.started_unix, process.ended_unix)),
        }
    }
    times.retain(|(from, until)| return until.saturating_sub(*from) >= FEWEST_SECONDS);
    return times;
}

/// The parts of `whole` between two moments, in which Steam saw no game. A launch
/// begins a part of its own: Steam may have missed the game, and then another
/// record tells of it.
fn without_game(processes: &[SeenProcess], whole: &PlaySession, (from, until): (u64, u64)) -> Vec<PlaySession>
{
    let launches = processes.iter().filter(|process| return process.program == Program::ManagerLaunch).map(|process| return process.started_unix);
    let mut ends: Vec<u64> = launches.filter(|launch| return *launch > from && *launch < until).collect();
    ends.push(until);
    let mut parts = Vec::new();
    let mut started_unix = from;
    for ended_unix in ends
    {
        let is_window = processes.iter().any(|process| {
            return process.program == Program::ManagerWindow && process.started_unix < ended_unix && process.ended_unix > started_unix;
        });
        // The one launch is several processes, one right after the other.
        if !is_window && ended_unix.saturating_sub(started_unix) < FEWEST_SECONDS
        {
            continue;
        }
        let what = if is_window { WhatRan::ManagerWindow } else { WhatRan::OnlyPrompt };
        parts.push(PlaySession { started_unix, ended_unix, what, ..whole.clone() });
        started_unix = ended_unix;
    }
    return parts;
}

/// Add a part to those before it. A game that goes on right after the last one
/// is the same: a launcher ended, and Steam started the game again.
pub(super) fn add_part(sessions: &mut Vec<PlaySession>, part: PlaySession)
{
    if let Some(last) = sessions.last_mut()
        && last.is_play()
        && part.is_play()
        && part.started_unix <= last.ended_unix.saturating_add(SECONDS_BETWEEN_PROGRAMS)
    {
        last.ended_unix = last.ended_unix.max(part.ended_unix);
        last.through_manager = if last.through_manager == Some(true) { Some(true) } else { part.through_manager.or(last.through_manager) };
        return;
    }
    sessions.push(part);
}
