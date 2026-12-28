//! The times that Steam counts as play, as far as the manager knows of them, and
//! what ran in each: the game, or only the manager that Steam started for it.

mod prompt_log;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

pub use self::prompt_log::sessions_in_prompt_log;

/// What ran for less than this was a start that failed, or a launcher closed.
pub const FEWEST_SECONDS: u64 = 60;

/// What ran in a time that Steam counts as play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhatRan
{
    #[default]
    Game,
    /// The manager's window was open, and no game.
    ManagerWindow,
    /// The launch prompt, what is prepared for a game before it starts, or a
    /// launch that did not get to the game.
    OnlyPrompt,
}

/// One time that Steam counts as play.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaySession
{
    /// Seconds since the Unix epoch.
    pub started_unix: u64,
    pub ended_unix: u64,
    pub what: WhatRan,
    /// Whether the manager or its prompt had a part in the start; nothing when no
    /// record says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub through_manager: Option<bool>,
    /// The time is from Steam's own log, and so is what ran.
    pub seen_by_steam: bool,
    /// The profile it was played with; nothing for the game without mods.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
    /// The mods the profile had switched on, when that was noted at the time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mods: Option<Vec<String>>,
    /// Whether the game ended with an error; nothing when no record of a run has
    /// how it ended.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<bool>,
    /// Started past the profiles: `without mods` was chosen.
    pub without_mods: bool,
}

impl PlaySession
{
    pub fn seconds(&self) -> u64
    {
        return self.ended_unix.saturating_sub(self.started_unix);
    }

    /// Whether it is told of. A game that ran so short did not start; the manager's
    /// window is play to Steam however short it was open.
    pub fn is_told(&self) -> bool
    {
        return self.what == WhatRan::ManagerWindow || self.seconds() >= FEWEST_SECONDS;
    }

    /// Whether the game itself ran.
    pub fn is_play(&self) -> bool
    {
        return self.what == WhatRan::Game;
    }

    /// Whether both records are of the same time: more than half of the shorter
    /// one lies in the other. A record of the launch also holds the minutes that
    /// went by before the game started.
    pub(crate) fn is_same_play(&self, other: &Self) -> bool
    {
        let shared = self.shared_seconds(other);
        let shorter = self.seconds().min(other.seconds());
        return shared > 0 && shared.saturating_mul(2) >= shorter;
    }

    pub(crate) fn shared_seconds(&self, other: &Self) -> u64
    {
        return self.ended_unix.min(other.ended_unix).saturating_sub(self.started_unix.max(other.started_unix));
    }

    /// How well what ran is known. Steam does not see each process: a program it
    /// saw did run, but one it did not see may have run all the same. So a game
    /// goes before a window, and that before the prompt alone. A game that
    /// neither Steam saw nor a record of a run tells the end of is only a guess.
    pub(crate) fn certainty(&self) -> u8
    {
        return match self.what
        {
            WhatRan::Game if self.seen_by_steam || self.failed.is_some() => 3,
            WhatRan::ManagerWindow => 2,
            WhatRan::OnlyPrompt => 1,
            WhatRan::Game => 0,
        };
    }

    /// What is said of a game does not hold for a time without one.
    fn without_details_of_a_game(self) -> Self
    {
        if self.is_play()
        {
            return self;
        }
        return Self { profile: None, mods: None, failed: None, without_mods: false, ..self };
    }
}

/// Put what `other` knows into `known`, which is of the same time. The one that is
/// more certain of what ran also has the better time. Where both say the same,
/// the time is that of Steam, and otherwise the shorter one: the record of a
/// launch begins before the game. Returns whether `known` changed.
pub(crate) fn merge_session(known: &mut PlaySession, other: PlaySession) -> bool
{
    let before = known.clone();
    let is_better = match other.certainty().cmp(&known.certainty())
    {
        Ordering::Greater => true,
        Ordering::Less => false,
        // Steam may have seen it go on since the last look.
        Ordering::Equal if other.seen_by_steam => true,
        Ordering::Equal => !known.seen_by_steam && other.seconds() < known.seconds(),
    };
    let (mut first, second) = if is_better { (other, before.clone()) } else { (before.clone(), other) };
    if first.is_play() && second.is_play()
    {
        first.profile = first.profile.or(second.profile);
        first.mods = first.mods.or(second.mods);
        first.failed = first.failed.or(second.failed);
        first.without_mods = first.profile.is_none() && (first.without_mods || second.without_mods);
    }
    first.through_manager = match (first.through_manager, second.through_manager)
    {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (first, second) => first.or(second),
    };
    *known = first.without_details_of_a_game();
    return *known != before;
}
