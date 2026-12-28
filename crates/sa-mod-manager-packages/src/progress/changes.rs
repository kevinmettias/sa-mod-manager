//! What differs between the checklists of two saves, and whether two saves can
//! be compared at all.

use crate::prelude::*;
use super::SaveChecklist;
use super::report::ProgressReport;
use super::schema::{ProgressCategory, ProgressItem, ProgressLayout};
use super::steps::ItemSteps;
use super::story::item_key;

/// One item that reads differently in two saves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChangedItem
{
    pub category_id: String,
    pub category: String,
    pub id: String,
    pub name: String,
    /// Done in the later save.
    pub is_done: bool,
}

/// An item that is done in neither save, and of which the later one has more, or less.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MovedItem
{
    pub category_id: String,
    pub category: String,
    pub id: String,
    pub name: String,
    /// How much of it the earlier save had; `None` when it had no figure for it.
    pub was: Option<usize>,
    /// How far the later save is.
    pub now: ItemSteps,
}

impl MovedItem
{
    /// `0 → 11`, or `12% → 18%`.
    #[must_use]
    pub fn in_words(&self) -> String
    {
        return self.now.in_words_from(self.was);
    }

    #[must_use]
    pub fn has_more(&self) -> bool
    {
        return self.was.is_none_or(|was| return self.now.done > was);
    }
}

/// Which checklist a save has. A game and its episodes share a save format and
/// have a checklist each; only saves of the same one tell a story together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecklistKind
{
    package: Option<String>,
    categories: Vec<String>,
}

impl ChecklistKind
{
    pub fn of(checklist: &SaveChecklist) -> Self
    {
        let package = checklist.annotated.package.as_ref().map(|package| return package.id.clone());
        return Self::new(package, &checklist.progress);
    }

    pub fn new(package: Option<String>, progress: &ProgressLayout) -> Self
    {
        return Self { package, categories: progress.categories.iter().map(|category| return category.id.clone()).collect() };
    }
}

/// The checklist of one save and what it found, for comparing it with another.
#[derive(Clone, Copy, Debug)]
pub struct Evaluated<'a>
{
    pub progress: &'a ProgressLayout,
    pub report: &'a ProgressReport,
}

/// An item that both saves tell about.
struct Compared<'a>
{
    category: &'a ProgressCategory,
    index: usize,
    item: &'a ProgressItem,
    was_done: bool,
    is_done: bool,
}

fn compared<'a>(then: Evaluated<'a>, now: Evaluated<'a>) -> impl Iterator<Item = Compared<'a>>
{
    let in_both = now.progress.categories.iter().zip(&now.report.categories).filter_map(move |(category, report)| {
        let mut old = then.progress.categories.iter().zip(&then.report.categories);
        let (old_category, old_report) = old.find(|(old, _)| return old.id == category.id)?;
        return Some((category, report, old_category, old_report));
    });
    return in_both.flat_map(|(category, report, old_category, old_report)| {
        let items = category.items.iter().zip(&report.item_states).enumerate();
        return items.filter_map(move |(index, (item, is_done))| {
            // The same package lists the same items in the same places.
            let at = match old_category.items.get(index)
            {
                Some(old) if old.id == item.id => index,
                _ => old_category.items.iter().position(|old| return old.id == item.id)?,
            };
            let was_done = old_report.item_states.get(at).copied().flatten()?;
            return Some(Compared { category, index, item, was_done, is_done: (*is_done)? });
        });
    });
}

/// The items that both saves tell about, and tell different things.
pub fn changed_items(then: Evaluated<'_>, now: Evaluated<'_>) -> Vec<ChangedItem>
{
    return compared(then, now)
        .filter(|item| return item.was_done != item.is_done)
        .map(|changed| {
            return ChangedItem {
                category_id: changed.category.id.clone(),
                category: changed.category.name.clone(),
                id: changed.item.id.clone(),
                name: changed.item.name.clone(),
                is_done: changed.is_done,
            };
        })
        .collect();
}

/// The items that are left to do in both saves and are further along in one of them. One
/// that has not opened yet is not told: its number can be that of what comes before it.
pub fn moved_items(then: Evaluated<'_>, now: Evaluated<'_>) -> Vec<MovedItem>
{
    return compared(then, now)
        .filter(|item| return !item.was_done && !item.is_done)
        .filter_map(|both| {
            let (category, item) = (both.category, both.item);
            let (was, steps) = now.report.moved_since(then.report, &category.id, &item.id)?;
            return Some(MovedItem {
                category_id: category.id.clone(),
                category: category.name.clone(),
                id: item.id.clone(),
                name: item.name.clone(),
                was,
                now: steps.clone(),
            });
        })
        .collect();
}

impl ProgressReport
{
    /// How much of an item the save of `then` had, and how far it is in this one. Nothing
    /// when that is the same, or when the item has not opened yet. The save of `then` can
    /// have had no figure for it: the game gives one to a girlfriend at the first date.
    #[must_use]
    pub fn moved_since(&self, then: &Self, category: &str, item: &str) -> Option<(Option<usize>, &ItemSteps)>
    {
        let key = item_key(category, item);
        let steps = self.steps.get(&key)?;
        let standing = self.story.as_ref().and_then(|story| return story.of(category, item));
        if steps.next.is_none() && standing.is_some_and(|standing| return standing.availability.is_shut())
        {
            return None;
        }
        let was = then.steps.get(&key).map(|steps| return steps.done);
        return (was.unwrap_or(0) != steps.done).then_some((was, steps));
    }

    /// How far an item is that is done in steps, or counts up to an amount.
    #[must_use]
    pub fn steps_of(&self, category: &str, item: &str) -> Option<&ItemSteps>
    {
        return self.steps.get(&item_key(category, item));
    }
}

/// How many items may be open again in a later save of the same playthrough,
/// such as those a player unticked.
const LOST_ON_THE_WAY: usize = 5;

/// Whether an item says something about the way of a playthrough. A game can
/// take extra content back, like districts a story mission loses, so only what
/// it needs for its own 100% counts, where the checklist tells that.
fn tells_the_way(progress: &ProgressLayout) -> impl Fn(&ProgressCategory, usize) -> bool
{
    let tells_needed = progress.tells_needed();
    return move |category, index| return !tells_needed || category.needed.names(index);
}

/// How many items that tell the way are done in a save.
pub fn done_on_the_way(save: Evaluated<'_>) -> usize
{
    let tells = tells_the_way(save.progress);
    let categories = save.progress.categories.iter().zip(&save.report.categories);
    return categories
        .map(|(category, report)| {
            let states = report.item_states.iter().enumerate();
            return states.filter(|(index, state)| return **state == Some(true) && tells(category, *index)).count();
        })
        .sum();
}

/// Whether the player of `then` can have gone on to `now`. A save set can hold
/// several playthroughs, and what is done stays done in each of them: a save
/// that misses most of what another one had belongs to somebody else's story.
pub fn can_lead_to(then: Evaluated<'_>, now: Evaluated<'_>) -> bool
{
    let tells = tells_the_way(now.progress);
    let lost = compared(then, now)
        .filter(|item| return item.was_done && !item.is_done && tells(item.category, item.index))
        .count();
    return lost <= LOST_ON_THE_WAY || lost.saturating_mul(2) <= done_on_the_way(then);
}
