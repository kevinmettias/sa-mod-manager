//! The log of the Steam launch prompt: when the game was started from it, and
//! when only the prompt or the manager's window was open.

use super::{PlaySession, WhatRan};

/// What the error of a launch says when the game itself had failed.
const GAME_HAD_RUN: &str = "game exited with";

/// The times that the prompt was there for the game in one folder. `unix_of`
/// turns the local time of a line into seconds since the epoch. Lines of another
/// kind are passed over, and so is what has no end in the log.
pub fn sessions_in_prompt_log(text: &str, is_game: &dyn Fn(&str) -> bool, unix_of: &dyn Fn(&str) -> Option<u64>) -> Vec<PlaySession>
{
    let mut sessions: Vec<PlaySession> = Vec::new();
    // By the process that wrote the lines, as two prompts can be open at once.
    let mut open: Vec<(&str, OpenPrompt)> = Vec::new();
    // Where in `sessions` a launch is that failed, and whose it was, until the
    // text of its error says whether the game had run.
    let mut failed: Option<(&str, usize)> = None;
    for line in text.lines()
    {
        let Some((stamp, process, message)) = parts_of(line) else
        {
            if line.contains(GAME_HAD_RUN)
                && let Some(launch) = failed.take().and_then(|(_, place)| return sessions.get_mut(place))
            {
                *launch = PlaySession { what: WhatRan::Game, failed: Some(true), ..launch.clone() };
            }
            continue;
        };
        failed = failed.filter(|(known, _)| return *known == process && !message.starts_with("exiting with "));
        if let Some(rest) = message.strip_prefix("started for ")
        {
            open.retain(|(known, _)| return *known != process);
            let folder = rest.split(" with `").next().unwrap_or(rest);
            if is_game(folder)
            {
                open.push((process, OpenPrompt { opened_unix: unix_of(stamp), running: None }));
            }
            continue;
        }
        let Some((_, prompt)) = open.iter_mut().find(|(known, _)| return *known == process) else
        {
            continue;
        };
        let Some(session) = prompt.read(message, unix_of(stamp)) else
        {
            continue;
        };
        if session.what == WhatRan::OnlyPrompt
        {
            failed = Some((process, sessions.len()));
        }
        sessions.push(session);
    }
    sessions.retain(|session| return session.is_play() || session.is_told());
    return sessions;
}

/// What the lines of one prompt told so far.
struct OpenPrompt
{
    opened_unix: Option<u64>,
    /// What the prompt started and waits for, with what is known of it.
    running: Option<PlaySession>,
}

impl OpenPrompt
{
    /// Take one more message; it may be the end of something.
    fn read(&mut self, message: &str, unix: Option<u64>) -> Option<PlaySession>
    {
        if message.starts_with("the dialog was closed")
        {
            return Some(PlaySession {
                started_unix: self.opened_unix?,
                ended_unix: unix?,
                what: WhatRan::OnlyPrompt,
                through_manager: Some(true),
                ..PlaySession::default()
            });
        }
        let (program, event) = started_or_ended(message)?;
        let Event::Ended { code } = event else
        {
            self.running = unix.map(|started_unix| {
                return PlaySession {
                    started_unix,
                    what: if program == Program::Window { WhatRan::ManagerWindow } else { WhatRan::Game },
                    through_manager: Some(true),
                    without_mods: program == Program::GameWithoutMods,
                    ..PlaySession::default()
                };
            });
            return None;
        };
        let ended = PlaySession { ended_unix: unix?, ..self.running.take()? };
        return Some(match program
        {
            // Its code tells what comes next, and not how it went.
            Program::Window => ended,
            // It may have failed long before the game.
            Program::Launch if code != "0" => PlaySession { what: WhatRan::OnlyPrompt, ..ended },
            Program::Launch | Program::GameWithoutMods => PlaySession { failed: Some(code != "0"), ..ended },
        });
    }
}

/// What the prompt starts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Program
{
    GameWithoutMods,
    Launch,
    Window,
}

enum Event<'a>
{
    Started,
    Ended { code: &'a str },
}

fn started_or_ended(message: &str) -> Option<(Program, Event<'_>)>
{
    const STARTS: [(&str, Program); 3] = [
        ("game started as process ", Program::GameWithoutMods),
        ("launch-active started as process ", Program::Launch),
        ("manager window opened as process ", Program::Window),
    ];
    const ENDS: [(&str, Program); 3] = [
        ("game exited with ", Program::GameWithoutMods),
        ("launch-active exited with ", Program::Launch),
        ("manager window closed with ", Program::Window),
    ];
    if let Some((_, program)) = STARTS.iter().find(|(words, _)| return message.starts_with(words))
    {
        return Some((*program, Event::Started));
    }
    return ENDS.iter().find_map(|(words, program)| {
        let code = message.strip_prefix(words)?.split(' ').next()?;
        return Some((*program, Event::Ended { code }));
    });
}

/// The time, the process and the message of `[<time>] shim <process>: <message>`.
fn parts_of(line: &str) -> Option<(&str, &str, &str)>
{
    let (stamp, rest) = line.strip_prefix('[')?.split_once("] shim ")?;
    let (process, message) = rest.split_once(": ")?;
    return Some((stamp, process, message));
}
