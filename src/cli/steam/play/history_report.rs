//! The report of `steam history`: the times at the game, and what changed.

use super::{grouped, play_time};
use crate::reporting::local_datetime;
use crate::workspace::steam_play::{Change, Event, PlaySession, SteamGame, WhatRan};

/// How many of each are shown without `--all`.
const SHOWN: usize = 20;

pub(super) fn lines(game: &SteamGame, all: bool) -> Vec<String>
{
    let history = &game.history;
    let shown = if all { usize::MAX } else { SHOWN };
    let name = game.app.name.as_deref().unwrap_or(&game.app.app_id);
    let mut lines = vec![format!("{name}: changes are noted since {}", local_datetime(history.first_look_unix))];
    let plays = history.plays().count();
    if plays > 0
    {
        lines.push(format!("{plays} known times at the game{}:", how_many_shown(plays, shown)));
        lines.extend(history.plays().rev().take(shown).map(|play| return play_line(game, play)));
    }
    let others: Vec<&PlaySession> = history.sessions.iter().filter(|session| return !session.is_play()).collect();
    if !others.is_empty()
    {
        let minutes = play_time(game.manager_minutes.saturating_mul(60));
        lines.push(format!("{minutes} without the game, which Steam counts as play{}:", how_many_shown(others.len(), shown)));
        lines.extend(others.iter().rev().take(shown).map(|session| {
            let what = if session.what == WhatRan::ManagerWindow { "only the manager's window was open" } else { "the launch prompt or the preparation of the game" };
            return format!("  {}  {}, {what}", local_datetime(session.started_unix), play_time(session.seconds()));
        }));
    }
    if !history.events.is_empty()
    {
        lines.push(format!("{} changes{}:", history.events.len(), how_many_shown(history.events.len(), shown)));
        lines.extend(history.events.iter().rev().take(shown).map(event_line));
    }
    return lines;
}

fn how_many_shown(count: usize, shown: usize) -> String
{
    return if count > shown { format!(", the last {shown}") } else { String::new() };
}

fn play_line(game: &SteamGame, play: &PlaySession) -> String
{
    let with = match (&play.profile, play.without_mods)
    {
        (Some(profile), _) => format!(", profile `{profile}`"),
        (None, true) => ", without mods".to_string(),
        (None, false) if play.through_manager == Some(false) => ", started outside the manager".to_string(),
        (None, false) => String::new(),
    };
    let mods = play.mods.as_ref().map_or_else(String::new, |mods| return format!(" with {} mods", mods.len()));
    let failed = if play.failed == Some(true) { ", ended with an error" } else { "" };
    let unlocked: Vec<&str> = game.history.unlocked_in(play).into_iter().map(|(_, name, _)| return name).collect();
    let unlocked = if unlocked.is_empty() { String::new() } else { format!("; unlocked {}", unlocked.join(", ")) };
    return format!("  {}  {}{with}{mods}{failed}{unlocked}", local_datetime(play.started_unix), play_time(play.seconds()));
}

fn event_line(event: &Event) -> String
{
    // cast: allow a count of the game, shown without what is behind the point
    let whole = |figure: f64| return grouped(figure.max(0.0) as u64);
    let what = match &event.what
    {
        Change::Played { minutes, total } =>
        {
            format!("{} more by Steam's count, {} in all", play_time(minutes.saturating_mul(60)), play_time(total.saturating_mul(60)))
        }
        Change::Unlocked { name, .. } => format!("unlocked \"{name}\""),
        Change::Locked { achievement } => format!("`{achievement}` is locked again"),
        Change::Build { from: Some(from), to } => format!("build {to} in place of {from}"),
        Change::Build { from: None, to } => format!("build {to} installed"),
        Change::Stat { name, from, to, .. } => format!("{name}: {} to {}", whole(*from), whole(*to)),
        Change::Screenshots { more } => format!("{more} more screenshots"),
    };
    let when = event.after_unix.map_or_else(String::new, |after| return format!(" (seen then; the look before was on {})", local_datetime(after)));
    return format!("  {}  {what}{when}", local_datetime(event.unix));
}
