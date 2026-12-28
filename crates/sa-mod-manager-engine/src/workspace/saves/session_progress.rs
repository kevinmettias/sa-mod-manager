//! What each time the game was played brought on the checklist: the saves of a
//! history, put to the times in which the game wrote them.

use crate::capabilities::progress::{ChangedItem, MovedItem};
use super::history_progress::{HistoryProgress, ProgressAtSave};
use super::save_place::SavePlace;

/// A game can write its save while it closes, and the end is written down before.
const SLACK_SECONDS: u64 = 5 * 60;

/// Saves that no known time has belong together when no more than this is between them.
const ONE_SITTING_SECONDS: u64 = 2 * 60 * 60;

/// One time the game was played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayTime
{
    /// Seconds since the Unix epoch.
    pub started_unix: u64,
    /// `None` while it is played.
    pub ended_unix: Option<u64>,
}

impl PlayTime
{
    fn holds(&self, unix: u64) -> bool
    {
        return self.started_unix <= unix && self.ended_unix.is_none_or(|ended| return unix <= ended.saturating_add(SLACK_SECONDS));
    }

    /// How long it lasted, once it is over.
    #[must_use]
    pub fn seconds(&self) -> Option<u64>
    {
        return self.ended_unix.map(|ended| return ended.saturating_sub(self.started_unix));
    }
}

/// The saves of one time the game was played, and what they have more than the save
/// before them.
#[derive(Clone, Debug)]
pub struct SessionProgress
{
    /// `None` for saves of a time that nothing recorded.
    pub time: Option<PlayTime>,
    /// When its first save was written, and its last.
    pub first_unix: u64,
    pub last_unix: u64,
    /// How many saves the game wrote in it.
    pub saves: usize,
    /// The save the player had when it began; `None` for the first save there is.
    pub before: Option<SavePlace>,
    /// What was done, and what no longer is.
    pub changed: Vec<ChangedItem>,
    /// What is further along without being done.
    pub moved: Vec<MovedItem>,
    /// How many points of the game's own percentage came with it.
    pub game_points: Option<f64>,
}

impl SessionProgress
{
    /// What was done in it.
    pub fn done(&self) -> impl Iterator<Item = &ChangedItem>
    {
        return self.changed.iter().filter(|item| return item.is_done);
    }

    /// When it began, as far as is known.
    #[must_use]
    pub fn started_unix(&self) -> u64
    {
        return self.time.map_or(self.first_unix, |time| return time.started_unix);
    }

    fn begun_with(save: &ProgressAtSave, time: Option<PlayTime>, before: Option<&ProgressAtSave>) -> Self
    {
        return Self {
            time,
            first_unix: save.kept.written_unix,
            last_unix: save.kept.written_unix,
            saves: 0,
            before: before.map(|before| return before.kept.place.clone()),
            changed: Vec::new(),
            moved: Vec::new(),
            game_points: None,
        };
    }

    /// Whether the save is of the same time.
    fn goes_on_with(&self, save: &ProgressAtSave, time: Option<PlayTime>) -> bool
    {
        let since = save.kept.written_unix.saturating_sub(self.last_unix);
        return self.time == time && (time.is_some() || since <= ONE_SITTING_SECONDS);
    }

    fn add(&mut self, save: &ProgressAtSave, before: Option<&ProgressAtSave>)
    {
        self.last_unix = save.kept.written_unix;
        self.saves = self.saves.saturating_add(1);
        for item in &save.changed
        {
            let is_same = |other: &ChangedItem| return other.category_id == item.category_id && other.id == item.id;
            // Done and undone in one time is as if it had not been.
            match self.changed.iter().position(is_same)
            {
                Some(at) if self.changed.get(at).is_some_and(|known| return known.is_done != item.is_done) =>
                {
                    self.changed.remove(at);
                }
                Some(_) => {}
                None => self.changed.push(item.clone()),
            }
        }
        for item in &save.moved
        {
            match self.moved.iter_mut().find(|other| return other.category_id == item.category_id && other.id == item.id)
            {
                // From where it was at first.
                Some(known) => *known = MovedItem { was: known.was, ..item.clone() },
                None => self.moved.push(item.clone()),
            }
        }
        let changed = &self.changed;
        self.moved.retain(|item| {
            return item.has_more() && !changed.iter().any(|done| return done.category_id == item.category_id && done.id == item.id);
        });
        let percent = |save: &ProgressAtSave| return save.game_percent.as_ref().map(|(percent, _)| return *percent);
        if let Some((now, then)) = percent(save).zip(before.and_then(percent))
        {
            self.game_points = Some(self.game_points.unwrap_or(0.0) + now - then);
        }
    }
}

/// The saves of `progress` by the time they were written in, the oldest first. A time
/// without a save brought nothing that is known, and is not among them. What the
/// player changed in the editor counts for none.
#[must_use]
pub fn progress_by_session(progress: &HistoryProgress, times: &[PlayTime]) -> Vec<SessionProgress>
{
    let mut sessions: Vec<SessionProgress> = Vec::new();
    let mut before: Option<&ProgressAtSave> = None;
    for save in &progress.saves
    {
        if !save.kept.is_edited
        {
            let written = save.kept.written_unix;
            // Of two that are close, the later: the slack of the first reaches into it.
            let time = times.iter().filter(|time| return time.holds(written)).max_by_key(|time| return time.started_unix).copied();
            if !sessions.last().is_some_and(|last| return last.goes_on_with(save, time))
            {
                sessions.push(SessionProgress::begun_with(save, time, before));
            }
            if let Some(session) = sessions.last_mut()
            {
                session.add(save, before);
            }
        }
        before = Some(save);
    }
    return sessions;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::PathBuf;
    use crate::workspace::saves::save_history::KeptSave;

    fn item(id: &str, is_done: bool) -> ChangedItem
    {
        return ChangedItem { category_id: "shells".to_string(), category: "Shells".to_string(), id: id.to_string(), name: id.to_string(), is_done };
    }

    fn save(written_unix: u64, percent: f64, changed: &[(&str, bool)]) -> ProgressAtSave
    {
        let path = PathBuf::from(format!("save of {written_unix}"));
        return ProgressAtSave {
            kept: KeptSave {
                place: SavePlace::File(path.clone()),
                written_unix,
                content: path,
                identity: written_unix.to_string(),
                is_edited: false,
                is_taken_back: false,
            },
            game_percent: Some((percent, percent.to_string())),
            done: 0,
            total: 10,
            needed: None,
            changed: changed.iter().map(|(id, is_done)| return item(id, *is_done)).collect(),
            moved: Vec::new(),
        };
    }

    fn time(started_unix: u64, ended_unix: Option<u64>) -> PlayTime
    {
        return PlayTime { started_unix, ended_unix };
    }

    fn names(session: &SessionProgress) -> Vec<&str>
    {
        return session.done().map(|item| return item.id.as_str()).collect();
    }

    #[test]
    fn each_save_counts_for_the_time_it_was_written_in()
    {
        let saves = vec![
            save(1000, 1.0, &[]),
            save(20_000, 2.0, &[("a", true)]),
            save(21_000, 2.5, &[("b", true), ("a", false)]),
            save(30_100, 4.0, &[("c", true)]),
        ];
        let progress = HistoryProgress { saves, left_out: Vec::new() };
        let times = [time(500, Some(2000)), time(19_000, Some(20_900)), time(30_000, None)];
        let sessions = progress_by_session(&progress, &times);
        assert_eq!(sessions.iter().map(|session| return session.time).collect::<Vec<_>>(), times.map(Some));
        let [first, second, now] = sessions.as_slice() else
        {
            panic!("three times, and not {sessions:?}");
        };
        assert!(first.before.is_none() && first.game_points.is_none(), "nothing came before it");
        assert_eq!((names(second), second.saves), (vec!["b"], 2), "written right after the end, and a was taken back");
        assert_eq!(second.game_points, Some(1.5));
        assert_eq!(second.before.as_ref().map(SavePlace::file_name).as_deref(), Some("save of 1000"));
        assert_eq!((names(now), now.game_points), (vec!["c"], Some(1.5)));
    }

    #[test]
    fn saves_of_a_time_nobody_recorded_are_put_together_by_when_they_were_written()
    {
        let saves = vec![save(1000, 1.0, &[]), save(2000, 1.0, &[("a", true)]), save(90_000, 1.0, &[("b", true)])];
        let sessions = progress_by_session(&HistoryProgress { saves, left_out: Vec::new() }, &[]);
        assert_eq!(sessions.iter().map(|session| return session.saves).collect::<Vec<_>>(), [2, 1]);
        assert!(sessions.iter().all(|session| return session.time.is_none()));
    }

    #[test]
    fn an_edit_is_nobodys_merit()
    {
        let mut edited = save(2000, 50.0, &[("a", true), ("b", true)]);
        edited.kept.is_edited = true;
        let saves = vec![save(1000, 1.0, &[]), edited, save(3000, 51.0, &[("c", true)])];
        let sessions = progress_by_session(&HistoryProgress { saves, left_out: Vec::new() }, &[time(900, Some(1100)), time(2900, Some(3100))]);
        let last = sessions.last().expect("two times");
        assert_eq!((names(last), last.game_points), (vec!["c"], Some(1.0)));
    }
}
