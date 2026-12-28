//! What each time the game was played brought on the checklist, for the pages that
//! tell it. It is worked out again only when one of its parts changed.

use super::{BTreeMap, ManagerWindow};
use super::telemetry::PlayedRun;
use crate::workspace::steam_play::SteamGame;
use crate::workspace::{HistoryProgress, PlayTime, SessionProgress, progress_by_session};
use std::sync::Arc;

/// Copying the files of the mods belongs to a run, but not to the time that was
/// measured for it.
const PREPARED_WITHIN: u64 = 15 * 60;
/// How long a run is taken to have lasted at the most when nothing says how it ended.
const LONGEST_UNKNOWN: u64 = 6 * 60 * 60;

/// What the sessions were worked out from.
struct Known
{
    /// Which reading of the saves.
    history: u64,
    steam: Option<Arc<SteamGame>>,
    runs: usize,
    playing_since: Option<u64>,
}

impl Known
{
    fn is_same(&self, other: &Self) -> bool
    {
        let is_same_game = match (&self.steam, &other.steam)
        {
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            (None, None) => true,
            _ => false,
        };
        return is_same_game && self.history == other.history && self.runs == other.runs && self.playing_since == other.playing_since;
    }
}

/// The sessions with a save, and the same by the run they were.
#[derive(Default)]
pub(crate) struct PlaySessions
{
    known: Option<Known>,
    /// The oldest first.
    each: Arc<Vec<SessionProgress>>,
    /// By the time a run began.
    of_runs: Arc<BTreeMap<u64, SessionProgress>>,
}

/// The time that each run took, up to the next one.
fn times_of_runs(runs: &[PlayedRun]) -> Vec<PlayTime>
{
    let ended = |run: &PlayedRun| {
        let length = run.lasted.map_or(LONGEST_UNKNOWN, |lasted| return lasted.saturating_add(PREPARED_WITHIN));
        return (!run.is_now).then(|| return run.created_unix.saturating_add(length));
    };
    let next = runs.iter().skip(1).map(|run| return Some(run.created_unix)).chain([None]);
    return runs
        .iter()
        .zip(next)
        .map(|(run, next)| {
            let ended_unix = ended(run).map(|ended| return next.map_or(ended, |next| return next.min(ended)));
            return PlayTime { started_unix: run.created_unix, ended_unix };
        })
        .collect();
}

fn by_run(progress: &HistoryProgress, runs: &[PlayedRun]) -> BTreeMap<u64, SessionProgress>
{
    let sessions = progress_by_session(progress, &times_of_runs(runs)).into_iter();
    return sessions.filter_map(|session| return session.time.map(|time| return (time.started_unix, session))).collect();
}

impl ManagerWindow
{
    /// The times with a save of the shown playthrough, the oldest first. The saves are
    /// read for it from the first time somebody asks.
    pub(crate) fn play_sessions(&mut self) -> Arc<Vec<SessionProgress>>
    {
        self.work_out_sessions();
        return self.completion.sessions.each.clone();
    }

    /// What each run brought, by the time it began. A run without a save is not there.
    pub(crate) fn progress_of_runs(&mut self) -> Arc<BTreeMap<u64, SessionProgress>>
    {
        self.work_out_sessions();
        return self.completion.sessions.of_runs.clone();
    }

    fn work_out_sessions(&mut self)
    {
        self.completion.history.is_wanted = true;
        let playing_since = self.game_watch.now().and_then(|now| return now.started_unix);
        let known = Known {
            history: self.completion.history.reading,
            steam: self.steam.shown.clone(),
            runs: self.telemetry.runs.len(),
            playing_since,
        };
        if self.completion.sessions.known.as_ref().is_some_and(|before| return before.is_same(&known))
        {
            return;
        }
        let runs = self.runs_until_now();
        let mut times: Vec<PlayTime> = match &known.steam
        {
            // Steam's record has the runs of the manager in it.
            Some(game) => game.history.plays().map(|play| return PlayTime { started_unix: play.started_unix, ended_unix: Some(play.ended_unix) }).collect(),
            None => times_of_runs(&runs),
        };
        if let Some(started_unix) = playing_since
        {
            times.retain(|time| return time.started_unix < started_unix);
            times.push(PlayTime { started_unix, ended_unix: None });
        }
        let nothing = HistoryProgress::default();
        let progress = self.completion.history.shown.as_ref().unwrap_or(&nothing);
        let each = progress_by_session(progress, &times);
        let of_runs = by_run(progress, &runs);
        self.completion.sessions = PlaySessions { known: Some(known), each: Arc::new(each), of_runs: Arc::new(of_runs) };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn run(created_unix: u64, lasted: Option<u64>, is_now: bool) -> PlayedRun
    {
        return PlayedRun { created_unix, profile: "Main".to_string(), lasted, has_failed: false, told: String::new(), is_now };
    }

    #[test]
    fn a_run_reaches_to_the_next_one_at_the_most()
    {
        let runs = [run(1000, Some(60), false), run(1200, None, false), run(100_000, Some(50), true)];
        let ends: Vec<Option<u64>> = times_of_runs(&runs).into_iter().map(|time| return time.ended_unix).collect();
        assert_eq!(ends, [Some(1200), Some(1200 + LONGEST_UNKNOWN), None], "the last is played now");
    }
}
