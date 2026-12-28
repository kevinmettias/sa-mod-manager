//! How fast a player gets on, and how long the rest takes at that speed.

use super::session_progress::SessionProgress;

/// The pace is that of the last hours: the start of a game goes at another speed.
const LAST_SECONDS: u64 = 10 * 3600;

/// Less than this tells no pace, in seconds played and in points of the percentage.
const LEAST_SECONDS: u64 = 2 * 3600;
const LEAST_POINTS: f64 = 1.0;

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
        let told = |session: &SessionProgress| return session.time?.lasted.zip(session.game_points);
        for (seconds, points) in sessions.iter().rev().filter_map(told)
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
    fn little_that_was_played_or_reached_tells_no_pace()
    {
        assert_eq!(PlayPace::of(&[]), None);
        assert_eq!(PlayPace::of(&[session(0, Some(1), Some(9.0))]), None);
        assert_eq!(PlayPace::of(&[session(0, Some(5), Some(0.4))]), None);
        assert_eq!(PlayPace::of(&[SessionProgress { time: None, ..session(0, Some(5), Some(9.0)) }]), None, "nobody knows how long it took");
    }
}
