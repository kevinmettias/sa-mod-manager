//! How a game's figures at Steam changed. Steam tells totals; what it told the
//! last time is kept here, and each look adds what is different since.

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use crate::app::SteamApp;
use crate::sessions::{PlaySession, merge_session};

pub const HISTORY_VERSION: u32 = 1;

/// Seconds of play that Steam's minutes cannot tell from none.
const SECONDS_PER_MINUTE: u64 = 60;

/// The record of one game for one account.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamHistory
{
    pub version: u32,
    pub app_id: String,
    pub first_look_unix: u64,
    pub last_look_unix: u64,
    /// What Steam said at the last look.
    pub seen: Seen,
    /// The oldest first.
    pub events: Vec<Event>,
    /// The times that Steam counted as play, the oldest first. In some only the
    /// manager was open: [`SteamHistory::plays`] has those with the game.
    pub sessions: Vec<PlaySession>,
}

/// The figures that are compared from one look to the next.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen
{
    pub minutes: Option<u64>,
    pub build_id: Option<u64>,
    pub unlocked: BTreeMap<String, Option<u64>>,
    pub stats: BTreeMap<String, f64>,
    pub screenshots: usize,
}

/// Something that changed between two looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event
{
    /// When it happened, where Steam says, or else when it was noticed.
    pub unix: u64,
    /// The look before; what Steam gives no time for happened after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_unix: Option<u64>,
    #[serde(flatten)]
    pub what: Change,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Change
{
    /// The play time at Steam grew.
    Played { minutes: u64, total: u64 },
    Unlocked { achievement: String, name: String },
    /// Steam no longer has it as unlocked: somebody took it back.
    Locked { achievement: String },
    /// Another build is installed.
    Build { from: Option<u64>, to: u64 },
    Stat { stat: String, name: String, from: f64, to: f64 },
    Screenshots { more: usize },
}

impl SteamHistory
{
    pub fn new(app_id: &str) -> Self
    {
        return Self { version: HISTORY_VERSION, app_id: app_id.to_string(), ..Self::default() };
    }

    /// Note what `app` says at `now_unix`. Returns the events this look added.
    /// The first look starts the record: it takes the unlock times that Steam
    /// has, and no play time, which was before it.
    pub fn look(&mut self, app: &SteamApp, now_unix: u64) -> usize
    {
        let is_first = self.first_look_unix == 0;
        let after = Some(self.last_look_unix).filter(|_| return !is_first);
        let mut changes = self.unlocks(app, now_unix, after);
        if !is_first
        {
            changes.extend(self.grown(app).into_iter().map(|what| return Event { unix: now_unix, after_unix: after, what }));
        }
        self.see(app);
        if is_first
        {
            self.first_look_unix = now_unix;
        }
        self.last_look_unix = now_unix;
        let count = changes.len();
        self.events.extend(changes);
        self.events.sort_by_key(|event| return event.unix);
        return count;
    }

    fn unlocks(&self, app: &SteamApp, now_unix: u64, after: Option<u64>) -> Vec<Event>
    {
        // Without a record of the account everything reads as locked, which
        // says nothing about what was unlocked before.
        if app.unlocked() == 0
        {
            return Vec::new();
        }
        let unlocked = app.achievements.iter().filter(|achievement| {
            return achievement.unlocked && !self.seen.unlocked.contains_key(&achievement.id);
        });
        let mut events: Vec<Event> = unlocked
            .map(|achievement| {
                return Event {
                    unix: achievement.unlocked_unix.unwrap_or(now_unix),
                    after_unix: after.filter(|_| return achievement.unlocked_unix.is_none()),
                    what: Change::Unlocked { achievement: achievement.id.clone(), name: achievement.name.clone() },
                };
            })
            .collect();
        let is_locked = |id: &str| return app.achievements.iter().any(|achievement| return achievement.id == id && !achievement.unlocked);
        events.extend(self.seen.unlocked.keys().filter(|id| return is_locked(id)).map(|id| {
            return Event { unix: now_unix, after_unix: after, what: Change::Locked { achievement: id.clone() } };
        }));
        return events;
    }

    fn grown(&self, app: &SteamApp) -> Vec<Change>
    {
        let mut changes = Vec::new();
        let total = app.played.as_ref().and_then(|played| return played.minutes);
        if let Some(total) = total
            && let Some(minutes) = total.checked_sub(self.seen.minutes.unwrap_or_default()).filter(|minutes| return *minutes > 0)
        {
            changes.push(Change::Played { minutes, total });
        }
        let build = app.install.as_ref().and_then(|install| return install.build_id);
        if let Some(to) = build.filter(|build| return self.seen.build_id != Some(*build))
        {
            changes.push(Change::Build { from: self.seen.build_id, to });
        }
        for stat in &app.stats
        {
            let from = self.seen.stats.get(&stat.id).copied().unwrap_or_default();
            // A whole number or one the game wrote: a difference is a change.
            if (stat.value - from).abs() > f64::EPSILON
            {
                changes.push(Change::Stat { stat: stat.id.clone(), name: stat.name.clone(), from, to: stat.value });
            }
        }
        if let Some(more) = app.screenshots.len().checked_sub(self.seen.screenshots).filter(|more| return *more > 0)
        {
            changes.push(Change::Screenshots { more });
        }
        return changes;
    }

    /// Keep what Steam said. A part it did not say this time stays as it was.
    fn see(&mut self, app: &SteamApp)
    {
        if let Some(minutes) = app.played.as_ref().and_then(|played| return played.minutes)
        {
            self.seen.minutes = Some(minutes);
        }
        if let Some(build) = app.install.as_ref().and_then(|install| return install.build_id)
        {
            self.seen.build_id = Some(build);
        }
        if app.unlocked() > 0
        {
            let unlocked = app.achievements.iter().filter(|achievement| return achievement.unlocked);
            self.seen.unlocked = unlocked.map(|achievement| return (achievement.id.clone(), achievement.unlocked_unix)).collect();
        }
        if !app.stats.is_empty()
        {
            self.seen.stats = app.stats.iter().map(|stat| return (stat.id.clone(), stat.value)).collect();
        }
        // An account that was not read has no word on its screenshots either.
        if app.played.is_some() && !app.gaps.iter().any(|gap| return gap.about == "screenshots")
        {
            self.seen.screenshots = app.screenshots.len();
        }
    }

    /// The times the game itself ran, the oldest first.
    pub fn plays(&self) -> impl DoubleEndedIterator<Item = &PlaySession>
    {
        return self.sessions.iter().filter(|session| return session.is_play());
    }

    /// How many minutes of the known times only the manager was open, to the
    /// nearest one.
    pub fn manager_minutes(&self) -> u64
    {
        let without_game = self.sessions.iter().filter(|session| return !session.is_play());
        let seconds = without_game.fold(0u64, |sum, session| return sum.saturating_add(session.seconds()));
        return seconds.saturating_add(SECONDS_PER_MINUTE / 2) / SECONDS_PER_MINUTE;
    }

    /// Add what several records say, in any order. The certain ones go first:
    /// what is then left over is told apart from them.
    pub fn add_sessions(&mut self, mut sessions: Vec<PlaySession>)
    {
        sessions.sort_by_key(|session| return Reverse(session.certainty()));
        for session in sessions
        {
            self.add_session(session);
        }
    }

    /// Add a time the game was played. One that is known gets what the other
    /// record of it did not say. Returns whether anything is new.
    pub fn add_session(&mut self, session: PlaySession) -> bool
    {
        if !session.is_told()
        {
            return false;
        }
        // A launch that was noted holds the preparation and the game, which Steam
        // tells apart: it is a record of the part that it shares most with.
        let same = self.sessions.iter_mut().filter(|known| return known.is_same_play(&session));
        let is_changed = match same.max_by_key(|known| return known.shared_seconds(&session))
        {
            Some(known) => merge_session(known, session),
            None =>
            {
                self.sessions.push(session);
                true
            }
        };
        // What Steam saw can be shorter than what was noted of a start that failed.
        self.sessions.retain(PlaySession::is_told);
        self.sessions.sort_by_key(|session| return session.started_unix);
        return is_changed;
    }

    /// The achievements unlocked while a session ran, with their times. Steam's
    /// clock and this one may differ by a little.
    pub fn unlocked_in(&self, session: &PlaySession) -> Vec<(&str, &str, u64)>
    {
        let from = session.started_unix.saturating_sub(SECONDS_PER_MINUTE);
        let until = session.ended_unix.saturating_add(SECONDS_PER_MINUTE);
        return self
            .events
            .iter()
            .filter(|event| return event.after_unix.is_none() && (from..=until).contains(&event.unix))
            .filter_map(|event| {
                return match &event.what
                {
                    Change::Unlocked { achievement, name } => Some((achievement.as_str(), name.as_str(), event.unix)),
                    _ => None,
                };
            })
            .collect();
    }

    /// The session in which something happened, when the manager knows of one.
    pub fn session_at(&self, unix: u64) -> Option<&PlaySession>
    {
        return self.plays().find(|session| {
            let from = session.started_unix.saturating_sub(SECONDS_PER_MINUTE);
            return (from..=session.ended_unix.saturating_add(SECONDS_PER_MINUTE)).contains(&unix);
        });
    }
}
