//! How much was played on each day. Steam has no such figure: it is made from
//! the times that the history knows of.

use serde::Serialize;
use std::collections::BTreeMap;
use crate::history::{Change, SteamHistory};
use crate::sessions::PlaySession;

/// Year, month and day.
type Date = (i64, u32, u32);

/// One day on which something happened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DayOfPlay
{
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub seconds: u64,
    /// How often the game was started on that day.
    pub times: usize,
    /// How many achievements were unlocked.
    pub unlocked: usize,
}

impl SteamHistory
{
    /// The days on which the game was played or an achievement unlocked, the
    /// oldest first. `date_of` says on which day a moment was. Play from before
    /// the first known time is in the total of Steam and in no day, and so are
    /// the minutes in which only the manager was open.
    pub fn days(&self, date_of: &dyn Fn(u64) -> Option<(i64, u32, u32)>) -> Vec<DayOfPlay>
    {
        let mut days: BTreeMap<Date, DayOfPlay> = BTreeMap::new();
        for session in self.plays()
        {
            add_session(&mut days, session, date_of);
        }
        for event in self.events.iter().filter(|event| return event.after_unix.is_none())
        {
            if matches!(event.what, Change::Unlocked { .. })
                && let Some(date) = date_of(event.unix)
            {
                let day = entry(&mut days, date);
                day.unlocked = day.unlocked.saturating_add(1);
            }
        }
        return days.into_values().collect();
    }
}

fn entry(days: &mut BTreeMap<Date, DayOfPlay>, date: Date) -> &mut DayOfPlay
{
    let (year, month, day) = date;
    return days.entry(date).or_insert(DayOfPlay { year, month, day, ..DayOfPlay::default() });
}

/// Give each day its part of a session that went past midnight.
fn add_session(days: &mut BTreeMap<Date, DayOfPlay>, session: &PlaySession, date_of: &dyn Fn(u64) -> Option<Date>)
{
    let mut from = session.started_unix;
    let mut is_start = true;
    while from < session.ended_unix
    {
        let Some(date) = date_of(from) else
        {
            return;
        };
        let until = end_of_day(from, session.ended_unix, date, date_of);
        let day = entry(days, date);
        day.seconds = day.seconds.saturating_add(until.saturating_sub(from));
        day.times = day.times.saturating_add(usize::from(is_start));
        is_start = false;
        from = until;
    }
}

/// The first moment after `from` that is on another day, or `last`.
fn end_of_day(from: u64, last: u64, date: Date, date_of: &dyn Fn(u64) -> Option<Date>) -> u64
{
    if date_of(last) == Some(date)
    {
        return last;
    }
    let (mut same, mut other) = (from, last);
    while other.saturating_sub(same) > 1
    {
        let middle = same.midpoint(other);
        if date_of(middle) == Some(date)
        {
            same = middle;
        }
        else
        {
            other = middle;
        }
    }
    return other;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::history::Event;
    use crate::sessions::WhatRan;

    const DAY: u64 = 86_400;
    const HOUR: u64 = 3600;

    #[test]
    fn a_night_at_the_game_counts_for_both_days()
    {
        let date_of = |unix: u64| return Some((1970, 1, u32::try_from(unix / DAY).ok()? + 1));
        let session = |started_unix: u64, ended_unix: u64| return PlaySession { started_unix, ended_unix, ..PlaySession::default() };
        let unlocked = Change::Unlocked { achievement: "A".to_string(), name: "First".to_string() };
        let history = SteamHistory {
            sessions: vec![
                PlaySession { what: WhatRan::ManagerWindow, ..session(DAY - 2 * HOUR, DAY - HOUR) },
                session(DAY - HOUR, DAY + 2 * HOUR),
                session(DAY + 5 * HOUR, DAY + 6 * HOUR),
            ],
            events: vec![
                Event { unix: 4 * DAY, after_unix: None, what: unlocked.clone() },
                // Steam gave no time for this one, so it belongs to no day.
                Event { unix: 5 * DAY, after_unix: Some(DAY), what: unlocked },
            ],
            ..SteamHistory::default()
        };
        let told: Vec<(u32, u64, usize, usize)> =
            history.days(&date_of).iter().map(|day| return (day.day, day.seconds, day.times, day.unlocked)).collect();
        assert_eq!(told, [(1, HOUR, 1, 0), (2, 3 * HOUR, 1, 0), (5, 0, 0, 1)]);
        assert_eq!((history.plays().count(), history.manager_minutes()), (2, 60), "nobody played while only the manager was open");
    }
}
