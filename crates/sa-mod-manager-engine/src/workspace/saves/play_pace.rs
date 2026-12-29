//! How fast a player gets on, and how long the rest takes at that speed.

use super::session_progress::SessionProgress;

/// The pace is that of the last hours: the start of a game goes at another speed.
const LAST_SECONDS: u64 = 10 * 3600;

/// Less than this tells no pace, in seconds played and in points of the percentage.
const LEAST_SECONDS: u64 = 2 * 3600;
const LEAST_POINTS: f64 = 1.0;

/// Less than this does not tell how long one thing takes, in seconds played and in things.
const LEAST_FOR_ONE: u64 = 3600;
const LEAST_THINGS: usize = 10;

/// Nobody comes so far in an hour. A save that did goes on from somebody else's, or things
/// were marked in it.
const MOST_POINTS_AN_HOUR: f64 = 20.0;

/// The sessions that were played as they stand, the last one first, with their seconds.
fn played(sessions: &[SessionProgress]) -> impl Iterator<Item = (u64, &SessionProgress)>
{
    let lasted = sessions.iter().rev().filter_map(|session| return Some((session.time?.lasted?, session)));
    // cast: allow the seconds of a session are far below what f64 holds exactly
    let is_played = |(seconds, session): &(u64, &SessionProgress)| return session.game_points.is_none_or(|points| return points <= MOST_POINTS_AN_HOUR * (*seconds as f64 / 3600.0));
    return lasted.filter(is_played);
}

/// How many seconds one thing of the checklist took in the last hours, with the way to it
/// and everything else that was done meanwhile. The oldest session stands first. Nothing
/// where they tell too little.
#[must_use]
pub fn seconds_for_one(sessions: &[SessionProgress]) -> Option<f64>
{
    let (mut lasted, mut things) = (0u64, 0usize);
    for (seconds, session) in played(sessions)
    {
        if lasted >= LAST_SECONDS
        {
            break;
        }
        lasted = lasted.saturating_add(seconds);
        things = things.saturating_add(session.done().count());
    }
    // cast: allow the seconds of a few sessions are far below what f64 holds exactly
    return (lasted >= LEAST_FOR_ONE && things >= LEAST_THINGS).then(|| return lasted as f64 / things as f64);
}

/// What the last hours of playing added to the game's own percentage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayPace
{
    pub seconds: u64,
    pub points: f64,
}

impl PlayPace
{
    /// The pace of the last of these sessions, the oldest of which stands first. Only a
    /// session counts that was played to its end and whose save tells the percentage.
    /// Nothing where they tell too little.
    #[must_use]
    pub fn of(sessions: &[SessionProgress]) -> Option<Self>
    {
        let mut pace = Self { seconds: 0, points: 0.0 };
        for (seconds, points) in played(sessions).filter_map(|(seconds, session)| return Some((seconds, session.game_points?)))
        {
            if pace.seconds >= LAST_SECONDS
            {
                break;
            }
            pace.seconds = pace.seconds.saturating_add(seconds);
            pace.points += points;
        }
        return (pace.seconds >= LEAST_SECONDS && pace.points >= LEAST_POINTS).then_some(pace);
    }

    /// How many hours so many points take at this pace.
    #[must_use]
    pub fn hours_for(&self, points: f64) -> f64
    {
        // cast: allow the seconds of a few sessions are far below what f64 holds exactly
        let hours = self.seconds as f64 / 3600.0;
        return hours / self.points * points.max(0.0);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::ChangedItem;
    use crate::workspace::saves::session_progress::PlayTime;

    fn session(started_unix: u64, hours: Option<u64>, game_points: Option<f64>) -> SessionProgress
    {
        let ended_unix = hours.map(|hours| return started_unix.saturating_add(hours.saturating_mul(3600)));
        return SessionProgress {
            time: Some(PlayTime { started_unix, ended_unix, lasted: hours.map(|hours| return hours.saturating_mul(3600)) }),
            first_unix: started_unix,
            last_unix: started_unix,
            saves: 1,
            before: None,
            changed: Vec::new(),
            moved: Vec::new(),
            game_points,
        };
    }

    #[test]
    fn the_last_hours_tell_how_long_the_rest_takes()
    {
        let sessions = [
            session(0, Some(9), Some(40.0)),
            session(100_000, Some(6), Some(8.0)),
            session(200_000, Some(4), None),
            session(300_000, Some(4), Some(12.0)),
            session(400_000, None, Some(3.0)),
        ];
        let pace = PlayPace::of(&sessions);
        assert_eq!(pace, Some(PlayPace { seconds: 36_000, points: 20.0 }), "without the first, long ago, and the one that goes on");
        assert_eq!(pace.map(|pace| return pace.hours_for(60.0)), Some(30.0));
        assert_eq!(pace.map(|pace| return pace.hours_for(-1.0)), Some(0.0));
    }

    #[test]
    fn what_was_done_in_the_last_hours_tells_how_long_one_thing_takes()
    {
        let thing = |number: usize, is_done: bool| return ChangedItem {
            category_id: "tags".to_string(),
            category: "Tags".to_string(),
            id: number.to_string(),
            name: number.to_string(),
            is_done,
        };
        let with = |hours: Option<u64>, done: usize, undone: usize| {
            let changed = (0..done).map(|number| return thing(number, true)).chain((0..undone).map(|number| return thing(number, false)));
            return SessionProgress { changed: changed.collect(), ..session(0, hours, None) };
        };
        assert_eq!(seconds_for_one(&[with(Some(12), 1, 0), with(Some(8), 60, 3), with(Some(2), 40, 0), with(None, 9, 0)]), Some(360.0));
        assert_eq!(seconds_for_one(&[with(Some(1), 9, 0)]), None, "too few things");
        assert_eq!(seconds_for_one(&[with(Some(0), 90, 0)]), None, "no time to speak of");
        assert_eq!(seconds_for_one(&[]), None);
    }

    #[test]
    fn a_leap_that_nobody_played_does_not_count()
    {
        let brought = session(0, Some(1), Some(97.0));
        let after = session(100_000, Some(4), Some(10.0));
        assert_eq!(PlayPace::of(std::slice::from_ref(&brought)), None, "the save of somebody else");
        assert_eq!(PlayPace::of(&[brought, after]), Some(PlayPace { seconds: 14_400, points: 10.0 }));
    }

    #[test]
    fn little_that_was_played_or_reached_tells_no_pace()
    {
        assert_eq!(PlayPace::of(&[]), None);
        assert_eq!(PlayPace::of(&[session(0, Some(1), Some(9.0))]), None);
        assert_eq!(PlayPace::of(&[session(0, Some(5), Some(0.4))]), None);
        assert_eq!(PlayPace::of(&[SessionProgress { time: None, ..session(0, Some(5), Some(9.0)) }]), None, "nobody knows how long it took");
    }
}
