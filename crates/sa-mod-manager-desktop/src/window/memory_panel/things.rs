//! A list that the game is known to have, such as its people, as the page shows it: those that are there now, narrowed
//! down by a search, and changed one by one or all together.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use crate::live_memory::things::{Thing, Things};
use super::keeper::SeenThings;
use super::{KeeperAsk, MemoryPanelState, ShownMemory};

/// What has changed in this time stands out.
const SHOWN_AS_CHANGED: Duration = Duration::from_secs(2);

/// The list that is looked into.
#[derive(Default)]
pub(crate) struct WatchedThings
{
    /// Its id. Nothing is read of the game while there is none.
    pub(crate) list: Option<String>,
    /// What the thread was asked for last.
    asked: Option<String>,
    pub(crate) search: String,
    /// Only what is no further away than this is shown.
    pub(crate) within: Option<u32>,
    /// The place of a thing in the list, and the column.
    pub(crate) chosen: Option<(u64, usize)>,
    /// The pointer is on the table. Its rows stay where they are then, or nobody could click one.
    pub(crate) is_pointed_at: bool,
    /// The places of the things in the order in which they are shown.
    order: Vec<u64>,
    now: Option<Arc<SeenThings>>,
    /// The look beside which changes are seen, and since when.
    before: Option<(Arc<SeenThings>, Instant)>,
}

/// What a cell says: the name of its value when it has one.
pub(crate) fn shown_cell(thing: &Thing, column: usize) -> String
{
    let cell = thing.cells.get(column);
    return cell.and_then(|cell| return cell.choice.clone().or_else(|| return cell.text.clone())).unwrap_or_else(|| return "\u{2013}".to_string());
}

impl WatchedThings
{
    pub(super) fn of(list: Option<String>) -> Self
    {
        return Self { list, ..Self::default() };
    }

    fn renew(&mut self, new: Option<Arc<SeenThings>>)
    {
        let is_newer = match (&new, &self.now)
        {
            (Some(new), Some(now)) => !Arc::ptr_eq(new, now),
            (new, now) => new.is_some() != now.is_some(),
        };
        if !is_newer
        {
            return;
        }
        let last = std::mem::replace(&mut self.now, new);
        let is_old = self.before.as_ref().is_none_or(|(_, since)| return since.elapsed() >= SHOWN_AS_CHANGED);
        if is_old
        {
            self.before = last.map(|last| return (last, Instant::now()));
        }
    }

    /// The things that are there and have the words of the search in one of their cells. Why there are none, when the
    /// game has no such list at the moment.
    pub(crate) fn seen(&self) -> Result<Vec<&Thing>, String>
    {
        let Some(now) = self.now.as_ref().filter(|now| return Some(&now.list) == self.list.as_ref()) else
        {
            return Ok(Vec::new());
        };
        let sought = self.search.trim().to_lowercase();
        let is_near = |thing: &&Thing| return self.within.is_none_or(|most| return thing.away.is_some_and(|away| return away <= f64::from(most)));
        let is_sought = |thing: &&Thing| return sought.is_empty() || (0..thing.cells.len()).any(|column| return shown_cell(thing, column).to_lowercase().contains(&sought));
        return now.things.as_ref().map(|things| return things.iter().filter(is_near).filter(is_sought).collect()).map_err(Clone::clone);
    }

    /// The same in the order in which they are shown: the nearest first, as far as that is known.
    pub(crate) fn in_order(&mut self) -> Result<Vec<Thing>, String>
    {
        let mut seen: Vec<Thing> = self.seen()?.into_iter().cloned().collect();
        if self.is_pointed_at
        {
            // Who has come since stands at the end.
            let earlier: HashMap<u64, usize> = self.order.iter().enumerate().map(|(index, slot)| return (*slot, index)).collect();
            seen.sort_by_key(|thing| return earlier.get(&thing.slot).copied().unwrap_or(usize::MAX));
        }
        else
        {
            seen.sort_by(|one, other| return one.away.unwrap_or(f64::INFINITY).total_cmp(&other.away.unwrap_or(f64::INFINITY)));
        }
        self.order = seen.iter().map(|thing| return thing.slot).collect();
        return Ok(seen);
    }

    /// How many there are, whatever is searched for.
    pub(crate) fn count(&self) -> usize
    {
        return self.now.as_ref().and_then(|now| return now.things.as_ref().ok()).map_or(0, Vec::len);
    }

    /// Whether the cell said something else a moment ago. Of one that has only just come nothing is known.
    pub(crate) fn has_changed(&self, thing: &Thing, column: usize) -> bool
    {
        let before = self.before.as_ref().filter(|(before, _)| return Some(&before.list) == self.list.as_ref());
        let before = before.and_then(|(before, _)| return before.things.as_ref().ok()?.iter().find(|before| return before.slot == thing.slot));
        return before.is_some_and(|before| return before.cells.get(column) != thing.cells.get(column));
    }
}

impl MemoryPanelState
{
    /// Let the thread look into the list that is chosen, and take in what it saw.
    pub(super) fn follow_things(&mut self, shown: &ShownMemory)
    {
        if self.things.list != self.things.asked
        {
            self.ask(KeeperAsk::Watch(self.things.list.clone()));
            self.things.asked.clone_from(&self.things.list);
            self.things.chosen = None;
        }
        self.things.renew(shown.things.clone());
    }

    /// Go to the thing whose cell is chosen.
    pub(crate) fn go_to_thing(&self, list: &Things)
    {
        if let Some((slot, _)) = self.things.chosen
        {
            self.ask(KeeperAsk::GoBeside { list: list.id.clone(), slot });
        }
    }

    /// Let the chosen cell say `text`, or its column for all things that the search shows.
    pub(crate) fn write_things(&self, list: &Things, text: &str, is_for_all: bool)
    {
        let (Some((slot, column)), Ok(seen)) = (self.things.chosen, self.things.seen()) else
        {
            return;
        };
        let Some(column) = list.columns.get(column) else
        {
            return;
        };
        let places = seen.iter().filter(|thing| return is_for_all || thing.slot == slot).map(|thing| return (thing.slot, thing.at)).collect();
        self.ask(KeeperAsk::WriteThings { list: list.id.clone(), column: column.id.clone(), places, text: text.to_string() });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::live_memory::table::Reading;

    fn seen(things: &[(u64, &str, &str)]) -> Arc<SeenThings>
    {
        let reading = |text: &str, choice: Option<&str>| return Reading { at: Some(1), text: Some(text.to_string()), choice: choice.map(str::to_string) };
        let things = things.iter().map(|(slot, health, who)| return Thing { slot: *slot, at: slot.saturating_mul(32), cells: vec![reading(health, None), reading("8", Some(who))], away: health.parse().ok() });
        return Arc::new(SeenThings { list: "people".to_string(), things: Ok(things.collect()) });
    }

    fn slots(watched: &WatchedThings) -> Vec<u64>
    {
        return watched.seen().expect("they are there").iter().map(|thing| return thing.slot).collect();
    }

    #[test]
    fn those_that_the_search_names_are_shown()
    {
        let mut watched = WatchedThings::of(Some("people".to_string()));
        assert_eq!(slots(&watched), [] as [u64; 0], "nothing was seen yet");
        watched.renew(Some(seen(&[(0, "100", "You"), (3, "80", "Grove Street"), (7, "55", "Grove Street")])));
        assert_eq!((slots(&watched), watched.count()), (vec![0, 3, 7], 3));
        watched.search = " grove".to_string();
        assert_eq!((slots(&watched), watched.count()), (vec![3, 7], 3));
        watched.list = Some("vehicles".to_string());
        assert_eq!(slots(&watched), [] as [u64; 0], "these are people, and no vehicles");
    }

    #[test]
    fn what_changed_is_seen_also_when_somebody_has_gone()
    {
        let mut watched = WatchedThings::of(Some("people".to_string()));
        watched.renew(Some(seen(&[(0, "100", "You"), (3, "80", "Grove Street"), (7, "55", "Grove Street")])));
        watched.renew(Some(seen(&[(0, "100", "You"), (7, "40", "Grove Street"), (9, "90", "Vagos")])));
        let changed: Vec<(u64, bool, bool)> = watched.seen().expect("they are there").iter().map(|thing| return (thing.slot, watched.has_changed(thing, 0), watched.has_changed(thing, 1))).collect();
        assert_eq!(changed, [(0, false, false), (7, true, false), (9, false, false)]);
    }

    #[test]
    fn the_nearest_is_first_and_nothing_moves_under_the_pointer()
    {
        // In these tests somebody is as far away as he is healthy.
        let mut watched = WatchedThings::of(Some("people".to_string()));
        let order = |watched: &mut WatchedThings| return watched.in_order().expect("they are there").iter().map(|thing| return thing.slot).collect::<Vec<_>>();
        watched.renew(Some(seen(&[(0, "100", "You"), (3, "80", "Grove Street"), (7, "55", "Grove Street")])));
        assert_eq!(order(&mut watched), [7, 3, 0]);
        watched.is_pointed_at = true;
        watched.renew(Some(seen(&[(0, "10", "You"), (3, "80", "Grove Street"), (5, "1", "Vagos"), (7, "90", "Grove Street")])));
        assert_eq!(order(&mut watched), [7, 3, 0, 5]);
        watched.is_pointed_at = false;
        assert_eq!(order(&mut watched), [5, 0, 3, 7]);
        watched.within = Some(50);
        assert_eq!((order(&mut watched), watched.count()), (vec![5, 0], 4));
    }

    #[test]
    fn a_game_without_the_list_says_why()
    {
        let mut watched = WatchedThings::of(Some("people".to_string()));
        watched.renew(Some(Arc::new(SeenThings { list: "people".to_string(), things: Err("the game has no people at the moment".to_string()) })));
        assert_eq!(watched.seen().expect_err("none"), "the game has no people at the moment");
    }
}
