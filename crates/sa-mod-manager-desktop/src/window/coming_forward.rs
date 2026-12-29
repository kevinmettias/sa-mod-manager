//! Bringing the window in front of the others when it opens.
//!
//! Windows lets a program take the front only while the person is working with
//! it. A window that a launcher opens (the Steam prompt, a shortcut, a command)
//! is otherwise shown behind whatever has the screen, and only its taskbar
//! button says that it is there.

use std::time::{Duration, Instant};
use eframe::egui;

/// How long after the window is first drawn it asks for the front, each time it
/// still does not have it. The first waits for the window to be shown at all.
const TRIES: [Duration; 3] = [Duration::from_millis(100), Duration::from_millis(400), Duration::from_millis(1200)];

/// How often the window looks again while it waits to ask.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

#[derive(Debug, Default)]
pub(crate) struct ComingForward
{
    /// Whether this window should come forward. One that opened beside a game
    /// that is starting must leave the screen to the game.
    is_wanted: bool,
    first_drawn: Option<Instant>,
    tries: usize,
}

impl ComingForward
{
    /// A window that comes forward when it opens.
    pub(crate) fn wanted() -> Self
    {
        return Self { is_wanted: true, ..Self::default() };
    }

    /// Ask Windows for the front while the window does not have it, a few times
    /// at most.
    pub(crate) fn step(&mut self, context: &egui::Context)
    {
        let has_front = context.input(|input| return input.viewport().focused);
        if self.is_due(has_front, Instant::now())
        {
            context.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.is_wanted
        {
            context.request_repaint_after(LOOK_AGAIN);
        }
    }

    /// Whether to ask for the front now. A window that has it, or that asked as
    /// often as it may, wants nothing more.
    fn is_due(&mut self, has_front: Option<bool>, now: Instant) -> bool
    {
        if !self.is_wanted
        {
            return false;
        }
        if has_front == Some(true)
        {
            self.is_wanted = false;
            return false;
        }
        let first_drawn = *self.first_drawn.get_or_insert(now);
        let Some(after) = TRIES.get(self.tries) else
        {
            self.is_wanted = false;
            return false;
        };
        if now.saturating_duration_since(first_drawn) < *after
        {
            return false;
        }
        self.tries = self.tries.saturating_add(1);
        return true;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn asks(forward: &mut ComingForward, start: Instant, has_front: Option<bool>, millis: u64) -> bool
    {
        let now = start.checked_add(Duration::from_millis(millis)).expect("a time after the start");
        return forward.is_due(has_front, now);
    }

    #[test]
    fn a_window_behind_the_others_asks_for_the_front_a_few_times_and_then_stops()
    {
        let start = Instant::now();
        let mut forward = ComingForward::wanted();
        assert!(!asks(&mut forward, start, None, 0), "not before it can be shown");
        assert!(asks(&mut forward, start, None, 100));
        assert!(!asks(&mut forward, start, Some(false), 200));
        assert!(asks(&mut forward, start, Some(false), 400));
        assert!(asks(&mut forward, start, Some(false), 1200));
        assert!(!asks(&mut forward, start, Some(false), 5000), "three times at most");
        assert!(!forward.is_wanted);
    }

    #[test]
    fn a_window_in_front_or_beside_a_starting_game_asks_nothing()
    {
        let start = Instant::now();
        let mut in_front = ComingForward::wanted();
        assert!(!asks(&mut in_front, start, Some(true), 100));
        assert!(!asks(&mut in_front, start, Some(false), 400), "it had the front once");
        let mut beside_game = ComingForward::default();
        assert!(!asks(&mut beside_game, start, Some(false), 100));
    }
}
