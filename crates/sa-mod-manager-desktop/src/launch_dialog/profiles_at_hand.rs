//! The profiles that can be played from the launch window, and when the game ran last.

use crate::prelude::*;
use crate::state::list_profile_names;
use crate::views::moments::{ago, lasting};
use crate::window::load_telemetry_summary;
use crate::workspace::steam_play::last_play;

/// One profile, as the launch window names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProfileAtHand
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) mods_on: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ProfilesAtHand
{
    pub(crate) all: Vec<ProfileAtHand>,
    /// The place of the active one among them.
    pub(crate) active: Option<usize>,
    /// When the game was played last, and for how long.
    pub(crate) last_played: Option<String>,
}

impl ProfilesAtHand
{
    /// Read them from the folder of a game. Nothing is written.
    pub(crate) fn read(game_root: &Path) -> Self
    {
        let folder = state_directory(game_root).join("profiles");
        let mut all: Vec<ProfileAtHand> = list_profile_names(game_root)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| {
                let profile = read_profile_json(&folder.join(format!("{id}.json"))).ok()?;
                let mods_on = profile.mods.iter().filter(|entry| return entry.enabled).count();
                return Some(ProfileAtHand { name: profile_label(&profile), id, mods_on });
            })
            .collect();
        all.sort_by_key(|profile| return profile.name.to_lowercase());
        let active_id = read_active_profile(game_root);
        let active = all.iter().position(|profile| return profile.id == active_id);
        return Self { all, active, last_played: last_played(game_root) };
    }
}

/// What the person calls the profile with this id, or the id where it cannot be read.
pub(super) fn name_of_profile(game_root: &Path, id: &str) -> String
{
    let file = state_directory(game_root).join("profiles").join(format!("{id}.json"));
    return read_profile_json(&file).map_or_else(|_| return id.to_string(), |profile| return profile_label(&profile));
}

/// When the game was closed last, and how long it had run, in seconds. Runs whose files stay in place are only in Steam's record, and what was started
/// without Steam only among the runs. The later one counts.
pub(crate) fn last_time_played(game_root: &Path) -> Option<(u64, Option<u64>)>
{
    let run = load_telemetry_summary(game_root, 0).ok().and_then(|summary| return summary.runs.last().cloned());
    let run = run.map(|run| return (run.created_unix.saturating_add(run.lasted.unwrap_or(0)), run.lasted));
    let play = last_play(game_root).map(|play| return (play.ended_unix, Some(play.seconds())));
    return run.into_iter().chain(play).max_by_key(|(ended, _)| return *ended);
}

fn last_played(game_root: &Path) -> Option<String>
{
    let (ended, lasted) = last_time_played(game_root)?;
    return Some(match lasted
    {
        Some(lasted) => format!("played {} for {}", ago(ended), lasting(lasted)),
        None => format!("played {}", ago(ended)),
    });
}

/// How many mods are on, in words.
pub(crate) fn mods_told(count: usize) -> String
{
    return match count
    {
        0 => "no mods on".to_string(),
        1 => "1 mod on".to_string(),
        _ => format!("{count} mods on"),
    };
}
