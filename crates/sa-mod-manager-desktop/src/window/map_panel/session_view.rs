//! One time of playing on the map: what was done in it is marked where it was done,
//! and the player goes from one time to the next.

use super::MapPanelState;
use super::changes::MapChanges;
use crate::workspace::SessionProgress;
use std::sync::Arc;

/// Which of them is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chosen
{
    /// So many before the last one. Without any, the one that a new save belongs to.
    BeforeLast(usize),
    /// The one whose first save was written then.
    Begun(u64),
}

/// The times of playing with a save, while the map shows one of them.
#[derive(Clone, Debug)]
pub(crate) struct SessionView
{
    chosen: Chosen,
    /// All of them, the oldest first.
    pub(crate) each: Arc<Vec<SessionProgress>>,
    /// The saves are still read for it.
    pub(crate) is_reading: bool,
    /// Why they cannot be.
    pub(crate) error: Option<String>,
    /// What the map marks is about the chosen one.
    is_on_map: bool,
    /// The one the map was moved to last.
    viewed: Option<u64>,
    /// A save came that is in none of these yet.
    has_newer: bool,
}

impl SessionView
{
    fn of(chosen: Chosen) -> Self
    {
        return Self { chosen, each: Arc::default(), is_reading: true, error: None, is_on_map: false, viewed: None, has_newer: false };
    }

    /// The number of the shown one.
    pub(crate) fn at(&self) -> Option<usize>
    {
        let last = self.each.len().checked_sub(1)?;
        return match self.chosen
        {
            Chosen::BeforeLast(back) => Some(last.saturating_sub(back)),
            Chosen::Begun(first_unix) => self.each.iter().position(|session| return session.first_unix == first_unix).or(Some(last)),
        };
    }

    pub(crate) fn shown(&self) -> Option<&SessionProgress>
    {
        return self.each.get(self.at()?);
    }

    /// Show the one with this number.
    pub(crate) fn choose(&mut self, number: usize)
    {
        let Some(session) = self.each.get(number) else
        {
            return;
        };
        let is_last = number.saturating_add(1) == self.each.len();
        // Who looks at the last one goes on to the next when it comes.
        self.chosen = if is_last { Chosen::BeforeLast(0) } else { Chosen::Begun(session.first_unix) };
        self.is_on_map = false;
    }

    /// The number of the one after the shown one, or before it.
    pub(crate) fn beside(&self, is_after: bool) -> Option<usize>
    {
        let at = self.at()?;
        let beside = if is_after { at.checked_add(1) } else { at.checked_sub(1) };
        return beside.filter(|beside| return *beside < self.each.len());
    }
}

impl MapPanelState
{
    fn open_view(&mut self, chosen: Chosen)
    {
        let mut view = SessionView::of(chosen);
        if let Some(open) = self.session.take()
        {
            (view.each, view.is_reading) = (open.each, open.is_reading);
        }
        self.session = Some(view);
        self.shares_shown = false;
        (self.changes, self.changes_wanted) = (None, false);
        self.selected = None;
        self.pins.selected = None;
    }

    /// Show what the last time of playing brought, or one so many before it.
    pub(crate) fn open_last_session(&mut self, before_last: usize)
    {
        self.open_view(Chosen::BeforeLast(before_last));
    }

    /// Show the one whose first save was written then.
    pub(crate) fn open_session(&mut self, first_unix: u64)
    {
        self.open_view(Chosen::Begun(first_unix));
    }

    pub(crate) fn close_session(&mut self)
    {
        if self.session.take().is_some()
        {
            (self.changes, self.changes_in_view) = (None, false);
        }
    }

    pub(crate) fn turn_sessions(&mut self)
    {
        if self.land_shown
        {
            self.turn_land();
        }
        if self.session.is_some() { self.close_session() } else { self.open_last_session(0) }
    }

    /// Go on to the next time of playing, or back to the one before.
    pub(crate) fn step_session(&mut self, is_after: bool)
    {
        if let Some(view) = &mut self.session
            && let Some(beside) = view.beside(is_after)
        {
            view.choose(beside);
        }
    }

    /// Whether the map is about what a time of playing brought, and all else on it less
    /// important.
    pub(crate) fn is_about_session(&self) -> bool
    {
        return self.session.as_ref().is_some_and(|view| return view.shown().is_some());
    }

    /// Whether the marks of a time of playing are still on their way.
    pub(crate) fn is_waiting_for_session(&self) -> bool
    {
        return self.session.as_ref().is_some_and(|view| return view.is_reading || !view.is_on_map);
    }

    /// A save came while a time of playing is looked at: go to the one it is in, once
    /// that is known.
    pub(super) fn expect_newer_session(&mut self)
    {
        if let Some(view) = &mut self.session
        {
            view.has_newer = true;
        }
    }

    /// Mark the chosen one of these times on the map. `reading` tells whether they are
    /// still read, or why they cannot be.
    pub(crate) fn take_sessions(&mut self, each: &Arc<Vec<SessionProgress>>, reading: (bool, Option<&String>))
    {
        let Some(view) = &mut self.session else
        {
            return;
        };
        (view.is_reading, view.error) = (reading.0, reading.1.cloned());
        let is_new = !Arc::ptr_eq(&view.each, each);
        if view.is_on_map && !is_new
        {
            return;
        }
        if is_new && std::mem::take(&mut view.has_newer)
        {
            view.chosen = Chosen::BeforeLast(0);
        }
        view.each = each.clone();
        view.is_on_map = true;
        let changes = view.shown().map(MapChanges::of_session);
        let first_unix = view.shown().map(|session| return session.first_unix);
        // Another save of the same time does not take the map out of somebody's hands.
        let is_another = first_unix != view.viewed;
        view.viewed = first_unix;
        self.changes = changes;
        if is_another
        {
            self.changes_in_view = true;
        }
        if !self.load.is_running()
            && let Some(map) = self.map.clone()
        {
            self.settle_changes(&map);
        }
    }
}

#[cfg(test)]
pub(crate) fn sample_sessions() -> Arc<Vec<SessionProgress>>
{
    use crate::capabilities::progress::{ChangedItem, ItemSteps, MovedItem};
    let done = |id: &str, name: &str| {
        return ChangedItem { category_id: "tags".to_string(), category: "Tags".to_string(), id: id.to_string(), name: name.to_string(), is_done: true };
    };
    let steps = ItemSteps { called: "fares".to_string(), done: 11, count: 50, next: None };
    let further = MovedItem { category_id: "tags".to_string(), category: "Tags".to_string(), id: "tag-2".to_string(), name: "Hilltop".to_string(), was: Some(3), now: steps };
    let session = |first_unix: u64, changed: Vec<ChangedItem>, moved: Vec<MovedItem>| {
        return SessionProgress { time: None, first_unix, last_unix: first_unix, saves: 1, before: None, changed, moved, game_points: None };
    };
    return Arc::new(vec![
        session(100_000, vec![done("tag-1", "Harbour wall")], vec![further]),
        session(200_000, Vec::new(), Vec::new()),
        session(300_000, vec![done("tag-2", "Hilltop"), done("health", "Maximum health")], Vec::new()),
    ]);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::News;
    use super::super::tests::sample_map;

    fn told(panel: &MapPanelState) -> Vec<(usize, News)>
    {
        return panel.changes.iter().flat_map(|changes| return changes.all()).map(|change| return (change.marker, change.news)).collect();
    }

    fn opened(before_last: usize) -> MapPanelState
    {
        let mut panel = MapPanelState::default();
        panel.show(Ok(sample_map()));
        panel.open_last_session(before_last);
        assert!(panel.is_waiting_for_session());
        panel.take_sessions(&sample_sessions(), (false, None));
        return panel;
    }

    #[test]
    fn a_time_of_playing_is_told_as_it_was_whatever_came_later()
    {
        let panel = opened(2);
        assert!(!panel.is_waiting_for_session());
        assert_eq!(told(&panel), [(0, News::Done), (1, News::Further { was: Some(3) })]);
        let map = panel.map.clone().expect("the map is shown");
        let changes = panel.changes.as_ref().expect("it brought something");
        let steps = map.model.markers.get(1).and_then(|marker| return changes.steps_of(&map, marker));
        assert_eq!(steps.map(|steps| return steps.in_words_from(Some(3))).as_deref(), Some("3 \u{2192} 11"));
    }

    #[test]
    fn one_goes_from_time_to_time_and_what_has_no_place_is_told_too()
    {
        let mut panel = opened(0);
        assert_eq!(told(&panel), [(1, News::Done)], "it is not done in the save that is shown, and was in that time");
        let changes = panel.changes.as_ref().expect("it brought something");
        assert_eq!(changes.elsewhere().iter().map(|item| return item.name.as_str()).collect::<Vec<_>>(), ["Maximum health"]);
        assert_eq!(changes.counts(), [2, 0, 0]);
        let sessions = panel.session.as_ref().map(|view| return view.each.clone()).expect("they are shown");
        panel.step_session(true);
        assert_eq!(panel.session.as_ref().and_then(SessionView::at), Some(2), "there is none after the last");
        panel.step_session(false);
        panel.take_sessions(&sessions, (false, None));
        assert!(told(&panel).is_empty() && panel.changes.is_some(), "one that brought nothing is one of them");
        panel.step_session(false);
        panel.take_sessions(&sessions, (false, None));
        assert_eq!(told(&panel).len(), 2);
        panel.close_session();
        assert!(panel.changes.is_none() && panel.session.is_none());
    }

    #[test]
    fn a_save_that_comes_meanwhile_is_told_with_the_time_it_belongs_to()
    {
        let mut panel = opened(2);
        let mut newer = sample_map();
        newer.model.markers.iter_mut().for_each(|marker| marker.state = crate::capabilities::world_map::MarkerState::Done);
        panel.show(Ok(newer));
        assert_eq!(told(&panel), [(0, News::Done), (1, News::Further { was: Some(3) })], "the card stays about what it says");
        panel.take_sessions(&sample_sessions(), (false, None));
        assert_eq!(told(&panel), [(1, News::Done)], "and goes on to the last one once that is known");
    }

    #[test]
    fn the_map_moves_for_another_time_only()
    {
        let mut panel = opened(0);
        assert!(std::mem::take(&mut panel.changes_in_view));
        panel.take_sessions(&sample_sessions(), (false, None));
        assert!(!panel.changes_in_view, "another save of the same time");
        panel.step_session(false);
        let sessions = sample_sessions();
        panel.take_sessions(&sessions, (false, None));
        assert!(std::mem::take(&mut panel.changes_in_view));
        panel.expect_newer_session();
        panel.take_sessions(&sessions, (true, None));
        assert_eq!(panel.session.as_ref().and_then(SessionView::at), Some(1), "the new save is not read yet");
        panel.take_sessions(&sample_sessions(), (false, None));
        assert_eq!(panel.session.as_ref().and_then(SessionView::at), Some(2), "what the player does now comes first");
    }
}
