//! The report of `steam game`: one line for each thing Steam knows.

use super::{grouped, play_time, share_of_players};
use crate::reporting::{human_bytes, local_datetime};
use crate::workspace::steam_play::{Install, OnlineFacts, Played, SteamApp, SteamGame};

/// How many of the days and of the news are shown.
const SHOWN: usize = 5;

pub(super) fn lines(game: &SteamGame) -> Vec<String>
{
    let app = &game.app;
    let mut lines = vec![format!("{} (app {})", app.name.as_deref().unwrap_or("a game without a name"), app.app_id)];
    let mut add = |about: &str, text: String| lines.push(format!("  {about:<14} {text}"));
    add("installed", app.install.as_ref().map_or_else(|| return "no".to_string(), |install| return installed(install, app)));
    if let Some(played) = &app.played
    {
        add("played", play_totals(played));
        if game.manager_minutes > 0
        {
            add("", format!("{} of it with only the manager open, which Steam counts too", play_time(game.manager_minutes.saturating_mul(60))));
        }
        if let Some(options) = &played.launch_options
        {
            add("launch options", options.clone());
        }
    }
    let days = game.days.iter().rev().filter(|day| return day.seconds > 0).take(SHOWN);
    let days: Vec<String> = days.map(|day| return format!("{}-{:02}-{:02} {}", day.year, day.month, day.day, play_time(day.seconds))).collect();
    if !days.is_empty()
    {
        add("last days", days.join(", "));
    }
    if !app.achievements.is_empty()
    {
        add("achievements", achievements(app));
    }
    if !app.dlc.is_empty()
    {
        let installed = app.dlc.iter().filter(|dlc| return dlc.installed).count();
        let owned = app.dlc.iter().filter(|dlc| return dlc.owned == Some(true)).count();
        add("extra content", format!("{} known, {owned} owned, {installed} installed", app.dlc.len()));
    }
    if let Some(cloud) = &app.cloud
    {
        let quota = cloud.quota_bytes.map_or_else(String::new, |quota| return format!(" of {}", human_bytes(quota)));
        let state = cloud.last_sync.as_deref().map_or_else(String::new, |state| return format!(", {state}"));
        add("cloud", format!("{} files, {}{quota}{state}", cloud.files, human_bytes(cloud.bytes)));
    }
    if !app.screenshots.is_empty()
    {
        let last = app.screenshots.iter().filter_map(|shot| return shot.taken_unix).max();
        let last = last.map_or_else(String::new, |last| return format!(", the last on {}", local_datetime(last)));
        add("screenshots", format!("{}{last}", app.screenshots.len()));
    }
    for (about, text) in game.online.iter().flat_map(told_online)
    {
        add(about, text);
    }
    for gap in &app.gaps
    {
        add("not known", format!("{}: {}", gap.about, gap.reason));
    }
    add("pages", "`steam open` lists them".to_string());
    return lines;
}

fn play_totals(played: &Played) -> String
{
    let mut parts = vec![played.minutes.map_or_else(
        || return "never".to_string(),
        |minutes| return format!("{} in all", play_time(minutes.saturating_mul(60))),
    )];
    if played.minutes_two_weeks > 0
    {
        parts.push(format!("{} in the last two weeks", play_time(played.minutes_two_weeks.saturating_mul(60))));
    }
    parts.extend(played.last_played_unix.map(|last| return format!("last on {}", local_datetime(last))));
    return parts.join(", ");
}

fn installed(install: &Install, app: &SteamApp) -> String
{
    let mut parts = Vec::new();
    parts.extend(install.build_id.map(|build| return format!("build {build}")));
    parts.extend(install.size_bytes.map(human_bytes));
    parts.extend(install.language.clone());
    parts.extend(install.branch.as_ref().map(|branch| return format!("branch {branch}")));
    parts.extend(install.updated_unix.map(|updated| return format!("updated {}", local_datetime(updated))));
    if !install.is_complete
    {
        parts.push("not completely installed".to_string());
    }
    if app.is_outdated()
    {
        parts.push("Steam has a newer build".to_string());
    }
    return parts.join(", ");
}

fn achievements(app: &SteamApp) -> String
{
    let unlocked = || return app.achievements.iter().filter(|one| return one.unlocked);
    let last = unlocked().max_by_key(|one| return one.unlocked_unix);
    let last = last.and_then(|one| return Some(format!(", the last \"{}\" on {}", one.name, local_datetime(one.unlocked_unix?))));
    let rarest = unlocked()
        .filter_map(|one| return Some((one, one.global_percent?)))
        .min_by(|(_, one), (_, other)| return one.total_cmp(other));
    let rarest = rarest.and_then(|(one, percent)| return Some(format!("; the rarest \"{}\", {}", one.name, share_of_players(Some(percent))?)));
    return format!("{} of {} unlocked{}{}", app.unlocked(), app.achievements.len(), last.unwrap_or_default(), rarest.unwrap_or_default());
}

fn told_online(online: &OnlineFacts) -> Vec<(&'static str, String)>
{
    let mut told = Vec::new();
    if let (Some(players), Some(asked)) = (online.players_now, online.players_now_unix)
    {
        told.push(("playing", format!("{} players on {}", grouped(players), local_datetime(asked))));
    }
    if let Some(store) = &online.store
    {
        let price = store.price.clone().unwrap_or_else(|| return "not for sale".to_string());
        let discount = if store.discount_percent > 0 { format!(", {}% off", store.discount_percent) } else { String::new() };
        told.push(("store", format!("{price}{discount}")));
    }
    for item in online.news.iter().take(SHOWN)
    {
        told.push(("news", format!("{}  {} ({})", local_datetime(item.unix), item.title, item.source)));
    }
    return told;
}
