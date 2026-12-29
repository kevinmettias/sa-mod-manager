//! When the memory of a game is left alone. A game that others play in too is not looked into, and
//! nothing here gets around a program that watches over a game.

use crate::capabilities::memory_layout::Guard;
use crate::game::GameContext;
use crate::game_launch::running_program_names;
use crate::prelude::{Path, state_directory};
use crate::workspace::{OnlinePolicy, profile_online_policy, read_active_profile};
use super::Purpose;

pub(super) fn watched_by(name: &str) -> String
{
    return format!("{name} watches over this game, so its memory is not opened; start the game without it for one player");
}

fn has_profile(game_root: &Path, profile: &str) -> bool
{
    return state_directory(game_root).join("profiles").join(format!("{profile}.json")).exists();
}

/// Why the memory of the game may not be opened, or nothing when it may.
pub(super) fn why_not(game_root: &Path, purpose: Purpose, guard: &Guard) -> Option<String>
{
    let profile = read_active_profile(game_root);
    let policy = match profile_online_policy(game_root, &profile)
    {
        Ok(policy) => policy,
        // A game that has no profile yet says nothing about it.
        Err(_) if !has_profile(game_root, &profile) => OnlinePolicy::Unspecified,
        Err(why) => return Some(format!("whether profile `{profile}` is for playing online cannot be read: {why}")),
    };
    if policy == OnlinePolicy::Online
    {
        return Some(format!("profile `{profile}` is for playing online, so the memory of the game is not opened"));
    }
    let is_watched = |name: &String| return guard.programs.iter().any(|watcher| return watcher.eq_ignore_ascii_case(name));
    if !guard.programs.is_empty()
        && let Some((name, _)) = running_program_names().into_iter().find(|(name, _)| return is_watched(name))
    {
        return Some(watched_by(&name));
    }
    if purpose == Purpose::Change && policy != OnlinePolicy::SinglePlayer && GameContext::resolve(game_root).has_online_services()
    {
        return Some(format!(
            "this game can be played online, and nothing says that profile `{profile}` is not; \
             if you play alone with it, say so with `profile-online {profile} single-player`"
        ));
    }
    return None;
}
