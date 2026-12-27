//! What the game's own 100% needs of a checklist. The rest is extra content:
//! worth listing, and nothing the game asks for.

use crate::prelude::*;
use super::report::{CategoryProgress, ProgressReport};
use super::schema::{ProgressCategory, ProgressItem, ProgressLayout};

/// `needed_for_game_percent` of a category: all of its items or none, or how
/// many of them are enough.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum NeededSchema
{
    All(bool),
    AnyOf(usize),
}

/// Which items of one category the game's own 100% needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Needed
{
    /// One flag per declared item.
    items: Vec<bool>,
    /// How many of those are enough, when it does not take all of them.
    enough: Option<usize>,
}

impl Needed
{
    /// `counts` says that the items are points of the game's own figure, which
    /// needs all of them; `own` holds what single items say for themselves.
    pub(super) fn resolve(schema: Option<NeededSchema>, counts: bool, own: &[Option<bool>]) -> Result<Self, String>
    {
        let (all, enough) = match schema
        {
            None => (counts, None),
            Some(NeededSchema::All(all)) => (all, None),
            Some(NeededSchema::AnyOf(enough)) => (true, Some(enough)),
        };
        let items: Vec<bool> = own.iter().map(|own| return own.unwrap_or(all)).collect();
        let needed = items.iter().filter(|needed| return **needed).count();
        if counts && needed < items.len()
        {
            return Err("counts toward the game's percentage, so the game needs all of its items".to_string());
        }
        if let Some(enough) = enough
            && !(1..=needed).contains(&enough)
        {
            return Err(format!("needs {enough} of {needed} items, which cannot be"));
        }
        return Ok(Self { items, enough: enough.filter(|enough| return *enough < needed) });
    }

    /// Whether the game needs anything here.
    pub(super) fn names_any(&self) -> bool
    {
        return self.items.contains(&true);
    }

    pub(super) fn names(&self, index: usize) -> bool
    {
        return self.items.get(index).copied().unwrap_or(false);
    }
}

/// How far a save is with what the game's own 100% needs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct NeededPart
{
    /// Never more than `total`: a jump beyond the 25 that are enough adds nothing.
    pub(crate) done: usize,
    pub(crate) total: usize,
    /// How many items there are to choose from, when not all are needed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) any_of: Option<usize>,
}

impl NeededPart
{
    pub(crate) fn is_complete(&self) -> bool
    {
        return self.done >= self.total;
    }

    pub(crate) fn percent(&self) -> f64
    {
        return super::report::progress_percent(self.done, self.total);
    }
}

impl ProgressCategory
{
    /// What the game needs of this category; `None` when that is nothing.
    pub(crate) fn needed_part(&self, report: &CategoryProgress) -> Option<NeededPart>
    {
        let needed: Vec<bool> = self
            .items
            .iter()
            .enumerate()
            .filter(|(index, item)| return self.needed.names(*index) && self.is_listed(report, &item.id))
            .map(|(index, _)| return report.item_states.get(index).copied().flatten() == Some(true))
            .collect();
        if needed.is_empty()
        {
            return None;
        }
        let total = self.needed.enough.unwrap_or(needed.len()).min(needed.len());
        // A save with a count alone names no items, only how many are done.
        let done = if needed.len() == report.total { report.done } else { needed.iter().filter(|done| return **done).count() };
        return Some(NeededPart {
            done: done.min(total),
            total,
            any_of: (total < needed.len()).then_some(needed.len()),
        });
    }

    /// Whether some of the items are enough for the game, and that many are done.
    fn has_enough(&self, report: &CategoryProgress) -> bool
    {
        return self.needed.enough.is_some() && self.needed_part(report).is_some_and(|part| return part.is_complete());
    }

    /// Which items belong to what the game needs, one flag for each: done for
    /// it, or still able to fill it. Once 25 of 50 are enough and done, the
    /// other 25 do not. Where all are needed, each of them is, whatever a total
    /// in the save says.
    pub(crate) fn needed_items(&self, report: &CategoryProgress) -> Vec<bool>
    {
        let has_enough = self.has_enough(report);
        let is_done = |index: usize| return report.item_states.get(index).copied().flatten() == Some(true);
        return (0..self.items.len())
            .map(|index| return self.needed.names(index) && (!has_enough || is_done(index)))
            .collect();
    }

    /// The category's report without the items the game does not need.
    pub(crate) fn needed_report(&self, report: &CategoryProgress) -> CategoryProgress
    {
        let mut only = report.clone();
        let needed = self.needed_items(report);
        if needed.iter().all(|needed| return *needed)
        {
            return only;
        }
        if report.missing == report.missing_items.len()
        {
            let is_needed = |item: &ProgressItem| {
                return self.items.iter().zip(&needed).any(|(own, needed)| return *needed && own.id == item.id);
            };
            only.missing_items.retain(is_needed);
            only.unknown_items.retain(is_needed);
            only.left_out_items.retain(is_needed);
            only.done = report.item_states.iter().zip(&needed).filter(|(state, needed)| return **state == Some(true) && **needed).count();
            only.missing = only.missing_items.len();
            only.unknown = only.unknown_items.len();
        }
        else if self.has_enough(report)
        {
            (only.missing, only.unknown) = (0, 0);
        }
        else
        {
            // A count alone does not say whether an extra item is among the done ones.
            return only;
        }
        only.total = only.done.saturating_add(only.missing).saturating_add(only.unknown);
        only.percent = super::report::progress_percent(only.done, only.total);
        return only;
    }

    /// Whether the checklist of this save has the item. One that only some
    /// installs have is left out of a save without a record of it.
    pub(crate) fn is_listed(&self, report: &CategoryProgress, item_id: &str) -> bool
    {
        return !report.left_out_items.iter().any(|left_out| return left_out.id == item_id);
    }
}

impl ProgressLayout
{
    /// Whether the package says what the game's own 100% needs. Without it
    /// nothing can be told apart, and no part may be called extra.
    pub(crate) fn tells_needed(&self) -> bool
    {
        return self.categories.iter().any(|category| return category.needed.names_any());
    }

    /// What the game needs of the whole checklist.
    pub(crate) fn needed_in_all(&self, report: &ProgressReport) -> Option<NeededPart>
    {
        let mut all: Option<NeededPart> = None;
        for (category, report) in self.categories.iter().zip(&report.categories)
        {
            if let Some(part) = category.needed_part(report)
            {
                let sum = all.get_or_insert_with(NeededPart::default);
                sum.done = sum.done.saturating_add(part.done);
                sum.total = sum.total.saturating_add(part.total);
            }
        }
        return all;
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn own(count: usize) -> Vec<Option<bool>>
    {
        return vec![None; count];
    }

    #[test]
    fn a_category_needs_what_it_says_and_points_need_all_of_it()
    {
        assert!(!Needed::resolve(None, false, &own(2)).expect("nothing said").names_any());
        assert_eq!(Needed::resolve(None, true, &own(2)).expect("points").items, [true, true]);
        let all = Needed::resolve(Some(NeededSchema::All(true)), false, &[None, Some(false)]).expect("all but one");
        assert_eq!((all.items.as_slice(), all.enough), ([true, false].as_slice(), None));
        let one = Needed::resolve(None, false, &[None, Some(true)]).expect("one item alone");
        assert_eq!(one.items, [false, true]);
    }

    #[test]
    fn enough_has_to_be_possible()
    {
        let any = |enough: usize| return Needed::resolve(Some(NeededSchema::AnyOf(enough)), false, &own(4));
        assert_eq!(any(3).expect("three of four").enough, Some(3));
        assert_eq!(any(4).expect("four of four").enough, None, "that is all of them");
        assert!(any(0).is_err() && any(5).is_err());
        assert!(Needed::resolve(Some(NeededSchema::All(false)), true, &own(1)).is_err(), "points are needed");
    }
}
