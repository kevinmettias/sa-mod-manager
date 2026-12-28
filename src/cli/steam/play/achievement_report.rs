//! The report of `steam achievements`: what is unlocked and when, and how far
//! the saves are with the rest.

use serde::Serialize;
use std::cmp::Reverse;
use super::{Listed, grouped, play_time, share_of_players};
use crate::prelude::Path;
use crate::reporting::local_datetime;
use crate::workspace::steam_play::{
    Achievement, LeftForAchievement, PlaySession, SavedAchievement, SavedAchievements, SteamGame, achievements_in_saves,
};

/// How many of the things that are left are named.
const NAMED: usize = 5;

/// One achievement with everything there is to say about it.
#[derive(Debug, Serialize)]
pub(super) struct Row
{
    #[serde(flatten)]
    pub(super) achievement: Achievement,
    /// How far the save is with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) in_save: Option<SavedAchievement>,
    /// Why no save can tell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) save_cannot_tell: Option<String>,
    /// The time at the game in which it was unlocked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) unlocked_in: Option<PlaySession>,
}

/// How far the saves in a folder are with what the game's package ties to them.
pub(super) fn saved(game: &SteamGame, game_root: Option<&Path>, listed: Listed) -> SavedAchievements
{
    return match (&game.ties, game_root)
    {
        (Some(ties), Some(game_root)) if listed != Listed::Unlocked => achievements_in_saves(game_root, ties),
        _ => SavedAchievements::default(),
    };
}

/// The unlocked ones, the newest first, and then the others, the nearest first.
pub(super) fn rows(game: &SteamGame, mut saved: SavedAchievements, listed: Listed) -> Vec<Row>
{
    let mut rows: Vec<Row> = game
        .app
        .achievements
        .iter()
        .filter(|one| return listed == Listed::All || (listed == Listed::Unlocked) == one.unlocked)
        .map(|achievement| {
            return Row {
                in_save: saved.each.remove(&achievement.id),
                save_cannot_tell: game.ties.as_ref().and_then(|ties| return ties.reason_untied(&achievement.id)).map(str::to_string),
                unlocked_in: achievement.unlocked_unix.and_then(|unix| return game.history.session_at(unix)).cloned(),
                achievement: achievement.clone(),
            };
        })
        .collect();
    rows.sort_by_key(|row| {
        let permille = progress_of(row).map_or(0, |(done, needed, _)| return done.saturating_mul(1000).checked_div(needed).unwrap_or(0));
        return (!row.achievement.unlocked, Reverse(row.achievement.unlocked_unix), Reverse(permille));
    });
    return rows;
}

/// How far the player is, by the save or else by Steam's own count.
fn progress_of(row: &Row) -> Option<(u64, u64, String)>
{
    if let Some(saved) = &row.in_save
    {
        return Some((saved.standing.done, saved.standing.needed, saved.standing.what.clone()));
    }
    let reported = row.achievement.reported.as_ref()?;
    // cast: allow a count or an amount of money, never below zero here
    let whole = |figure: f64| return figure.max(0.0) as u64;
    return Some((whole(reported.reached), whole(reported.needed), "by Steam's count".to_string()));
}

pub(super) fn lines(game: &SteamGame, rows: &[Row], show_hidden: bool) -> Vec<String>
{
    let app = &game.app;
    let name = app.name.as_deref().unwrap_or(&app.app_id);
    if app.achievements.is_empty()
    {
        return vec![format!("{name} has no achievements that Steam's files on this computer know of")];
    }
    let mut lines = vec![format!("{name}: {} of {} achievements unlocked", app.unlocked(), app.achievements.len())];
    let (unlocked, locked): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|row| return row.achievement.unlocked);
    if !unlocked.is_empty()
    {
        lines.push("unlocked:".to_string());
        lines.extend(unlocked.into_iter().map(unlocked_line));
    }
    let (secret, open): (Vec<&Row>, Vec<&Row>) = locked.into_iter().partition(|row| return row.achievement.hidden && !show_hidden);
    if !open.is_empty()
    {
        lines.push("to unlock:".to_string());
        lines.extend(open.into_iter().flat_map(locked_lines));
    }
    if !secret.is_empty()
    {
        lines.push(format!("and {} hidden ones, which `--hidden` tells", secret.len()));
    }
    return lines;
}

fn unlocked_line(row: &Row) -> String
{
    let one = &row.achievement;
    let when = one.unlocked_unix.map_or_else(|| return "at a time Steam does not say".to_string(), local_datetime);
    let share = share_of_players(one.global_percent).map_or_else(String::new, |share| return format!(", {share}"));
    let played = row.unlocked_in.as_ref().map_or_else(String::new, |play| {
        let profile = play.profile.as_ref().map_or_else(String::new, |profile| return format!(" with the profile `{profile}`"));
        return format!(", after {} at the game{profile}", play_time(one.unlocked_unix.unwrap_or_default().saturating_sub(play.started_unix)));
    });
    return format!("  {when}  {}: {}{share}{played}", one.name, one.description.trim());
}

fn locked_lines(row: &Row) -> Vec<String>
{
    let one = &row.achievement;
    let share = share_of_players(one.global_percent).map_or_else(String::new, |share| return format!(" ({share})"));
    let mut lines = vec![format!("  {}: {}{share}", one.name, one.description.trim())];
    if let Some((done, needed, what)) = progress_of(row)
    {
        lines.push(format!("      {} of {} {what}", grouped(done), grouped(needed)));
    }
    if let Some(saved) = &row.in_save
    {
        lines.extend(what_the_save_says(saved));
    }
    else if let Some(reason) = &row.save_cannot_tell
    {
        lines.push(format!("      the save cannot tell: {reason}"));
    }
    return lines;
}

fn what_the_save_says(saved: &SavedAchievement) -> Vec<String>
{
    let standing = &saved.standing;
    let mut lines = Vec::new();
    if !standing.left.is_empty()
    {
        let names: Vec<String> = standing.left.iter().take(NAMED).map(LeftForAchievement::in_words).collect();
        let more = standing.left.len().saturating_sub(names.len());
        let more = if more > 0 { format!(", and {more} more") } else { String::new() };
        lines.push(format!("      left: {}{more}", names.join(", ")));
    }
    if standing.unknown > 0
    {
        lines.push(format!("      the save has no word on {} more", standing.unknown));
    }
    if let Some(also) = &standing.also
    {
        lines.push(format!("      and besides: {also}"));
    }
    if standing.is_met() && standing.also.is_none()
    {
        lines.push("      the save has all of it, and Steam did not unlock it".to_string());
    }
    return lines;
}
