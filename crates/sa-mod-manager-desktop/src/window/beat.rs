//! How soon the window is drawn again when nothing asks for it. Times that are told go on,
//! and a finished run is noticed. At rest that is seldom: the window is open beside a game
//! for hours, and every picture of it takes something from the game.

use std::time::{Duration, Instant};

/// The pause while something goes on: one step often leads to the next.
const AWAKE: Duration = Duration::from_millis(250);

/// The pause while nobody touches the window and nothing happens.
const AT_REST: Duration = Duration::from_secs(2);

/// So long after something happened the window is still awake.
const STAYS_AWAKE: Duration = Duration::from_secs(3);

/// A picture can come a little before its time without a reason.
pub(crate) const BEAT_TOLERANCE: Duration = Duration::from_millis(60);

#[derive(Default)]
pub(crate) struct Beat
{
    /// A picture before this moment has a reason: the mouse, a key, or something that
    /// was read.
    due: Option<Instant>,
    awake_until: Option<Instant>,
}

impl Beat
{
    /// The pause until the next picture, asked for while one is drawn. `longest` is what
    /// others can wait at most.
    pub(super) fn next(&mut self, now: Instant, longest: Duration) -> Duration
    {
        if self.due.is_none_or(|due| return now < due)
        {
            self.awake_until = now.checked_add(STAYS_AWAKE);
        }
        let is_awake = self.awake_until.is_some_and(|until| return now < until);
        let pause = if is_awake { AWAKE } else { AT_REST }.min(longest);
        self.due = now.checked_add(pause.saturating_sub(BEAT_TOLERANCE));
        return pause;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    /// Draw whenever it is time until `seconds` have passed; how often that was.
    fn left_alone(beat: &mut Beat, now: &mut Instant, seconds: u64) -> usize
    {
        let end = now.checked_add(Duration::from_secs(seconds)).expect("a moment soon");
        let mut drawn = 0_usize;
        while *now < end
        {
            *now = now.checked_add(beat.next(*now, LONG)).expect("a moment soon");
            drawn = drawn.saturating_add(1);
        }
        return drawn;
    }

    #[test]
    fn a_window_that_is_left_alone_comes_to_rest()
    {
        let (mut beat, mut now) = (Beat::default(), Instant::now());
        assert!(left_alone(&mut beat, &mut now, 3) >= 12, "it has just been opened");
        assert_eq!(left_alone(&mut beat, &mut now, 60), 30);
    }

    #[test]
    fn whatever_happens_wakes_it_for_a_moment()
    {
        let (mut beat, mut now) = (Beat::default(), Instant::now());
        left_alone(&mut beat, &mut now, 20);
        assert_eq!(beat.next(now, LONG), AT_REST);
        // The mouse is moved long before the next picture was due.
        now = now.checked_add(Duration::from_millis(700)).expect("a moment soon");
        assert_eq!(beat.next(now, LONG), AWAKE);
        now = now.checked_add(AWAKE).expect("a moment soon");
        assert_eq!(beat.next(now, LONG), AWAKE, "and what follows is seen soon as well");
        left_alone(&mut beat, &mut now, 4);
        assert_eq!(beat.next(now, LONG), AT_REST);
    }

    #[test]
    fn nobody_waits_longer_than_they_can()
    {
        let (mut beat, mut now) = (Beat::default(), Instant::now());
        let longest = Duration::from_secs(1);
        for _ in 0..20
        {
            now = now.checked_add(beat.next(now, longest)).expect("a moment soon");
        }
        assert_eq!(beat.next(now, longest), longest);
    }
}
