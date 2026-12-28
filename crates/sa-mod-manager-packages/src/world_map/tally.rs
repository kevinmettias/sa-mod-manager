//! How much is done, counted in one way for the whole map, a region, a place and
//! whatever is drawn together.
//!
//! Of some categories the save has only a number: how many items are done, and not
//! which. Where all of them are together, that number is the figure. Of a part of
//! them only some is certain: with 6 of 10 done, at least 5 of any 9 are.

use std::collections::BTreeMap;
use crate::progress::{CategoryProgress, ProgressReport};
use super::model::MarkerState;

/// How much of something is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Tally
{
    pub done: usize,
    /// What the save says is not done.
    pub missing: usize,
    /// What the save only counts, together with more that is somewhere else:
    /// nobody can tell whether it is done.
    pub unsure: usize,
    pub total: usize,
}

impl Tally
{
    pub fn count(&mut self, is_done: bool)
    {
        self.add(if is_done { MarkerState::Done } else { MarkerState::Missing });
    }

    fn add(&mut self, state: MarkerState)
    {
        self.total = self.total.saturating_add(1);
        match state
        {
            MarkerState::Done => self.done = self.done.saturating_add(1),
            MarkerState::Missing => self.missing = self.missing.saturating_add(1),
            MarkerState::Unknown => {}
        }
    }

    /// Both together.
    #[must_use]
    pub fn and(self, other: Self) -> Self
    {
        return Self {
            done: self.done.saturating_add(other.done),
            missing: self.missing.saturating_add(other.missing),
            unsure: self.unsure.saturating_add(other.unsure),
            total: self.total.saturating_add(other.total),
        };
    }

    /// What is certain of `items` items of a category that the save only counts;
    /// nothing for one whose items it tells apart.
    #[must_use]
    pub fn of_counted(category: &CategoryProgress, items: usize) -> Option<Self>
    {
        if !leaves_some_open(category)
        {
            return None;
        }
        let (done, missing) = (items.saturating_sub(category.missing), items.saturating_sub(category.done));
        let unsure = items.saturating_sub(done).saturating_sub(missing);
        return Some(Self { done, missing, unsure, total: items });
    }

    /// What is not known to be done. Of what is unsure it is the most that can be left.
    #[must_use]
    pub fn left(&self) -> usize
    {
        return self.total.saturating_sub(self.done);
    }

    /// What is missing, and what may be. An item that the save has no word on is neither.
    #[must_use]
    pub fn open(&self) -> usize
    {
        return self.missing.saturating_add(self.unsure);
    }

    /// Whether there is something and all of it is done.
    #[must_use]
    pub fn is_complete(&self) -> bool
    {
        return self.total > 0 && self.done >= self.total;
    }

    /// `6 of 10 done`, or that nobody can tell.
    #[must_use]
    pub fn in_words(&self) -> String
    {
        return match (self.unsure, self.done)
        {
            (0, done) => format!("{done} of {} done", self.total),
            (_, 0) if self.total == 1 => "nobody can tell whether it is done".to_string(),
            (_, 0) => format!("nobody can tell which of these {} are done", self.total),
            (_, done) => format!("at least {done} of {} done", self.total),
        };
    }

    /// `6/10` for a narrow place; `5+/9` when more may be done and `?/5` when
    /// nobody can tell.
    #[must_use]
    pub fn figures(&self) -> String
    {
        return match (self.unsure, self.done)
        {
            (0, done) => format!("{done}/{}", self.total),
            (_, 0) => format!("?/{}", self.total),
            (_, done) => format!("{done}+/{}", self.total),
        };
    }
}

impl From<&CategoryProgress> for Tally
{
    /// The whole category, by the checklist's own figures.
    fn from(category: &CategoryProgress) -> Self
    {
        return Self { done: category.done, missing: category.missing, unsure: 0, total: category.total };
    }
}

/// Whether more of the category is missing than the items the save names: it
/// then tells how many are done, and not which.
pub(super) fn leaves_some_open(category: &CategoryProgress) -> bool
{
    return category.missing > category.item_states.iter().filter(|state| return **state == Some(false)).count();
}

/// How much is done of these items, each given by its category and its state.
#[must_use]
pub fn tallies<'a>(report: &ProgressReport, items: impl IntoIterator<Item = (&'a str, MarkerState)>) -> BTreeMap<&'a str, Tally>
{
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    for (category, state) in items
    {
        tallies.entry(category).or_default().add(state);
    }
    for (id, tally) in &mut tallies
    {
        let untold = tally.total.saturating_sub(tally.done).saturating_sub(tally.missing);
        if untold == 0
        {
            continue;
        }
        let category = report.categories.iter().find(|category| return category.id == **id);
        if let Some(counted) = category.and_then(|category| return Tally::of_counted(category, untold))
        {
            *tally = Tally { total: tally.total.saturating_sub(untold), ..*tally }.and(counted);
        }
    }
    return tallies;
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn exports(done: usize) -> CategoryProgress
    {
        const ITEMS: usize = 10;
        return CategoryProgress {
            id: "exports".to_string(),
            name: "Exports".to_string(),
            done,
            missing: ITEMS.saturating_sub(done),
            unknown: 0,
            total: ITEMS,
            percent: 0.0,
            count: Some(done),
            unknown_reason: Some("the save stores only a count".to_string()),
            not_counted: None,
            missing_items: Vec::new(),
            unknown_items: Vec::new(),
            left_out_items: Vec::new(),
            marked_by_hand: Vec::new(),
            item_states: vec![None; ITEMS],
        };
    }

    #[test]
    fn a_count_is_the_figure_for_all_and_sets_limits_for_a_part()
    {
        let of = |items: usize| return Tally::of_counted(&exports(6), items).expect("the save only counts them");
        assert_eq!(of(10), Tally::from(&exports(6)));
        assert_eq!((of(10).in_words(), of(10).figures(), of(10).left()), ("6 of 10 done".to_string(), "6/10".to_string(), 4));
        // One of the ten is somewhere else, and it is done or it is not.
        assert_eq!(of(9), Tally { done: 5, missing: 3, unsure: 1, total: 9 });
        assert_eq!((of(9).in_words(), of(9).figures(), of(9).open()), ("at least 5 of 9 done".to_string(), "5+/9".to_string(), 4));
        assert_eq!(of(3), Tally { done: 0, missing: 0, unsure: 3, total: 3 });
        assert_eq!((of(3).in_words(), of(3).figures()), ("nobody can tell which of these 3 are done".to_string(), "?/3".to_string()));
        assert_eq!(Tally::of_counted(&exports(10), 5), None, "with all of them done every item is known");
    }

    #[test]
    fn what_the_save_has_no_word_on_is_left_and_not_missing()
    {
        let report = ProgressReport {
            package: None,
            save_doubt: None,
            count_doubt: None,
            game_percent: None,
            campaign: None,
            save_name: None,
            played_seconds: None,
            true_percent_by_item: 0.0,
            true_percent_by_category: 0.0,
            categories: vec![exports(6)],
            story: None,
            skills: Vec::new(),
            steps: BTreeMap::new(),
        };
        let unknown = ("exports", MarkerState::Unknown);
        let items = [("tags", MarkerState::Done), ("tags", MarkerState::Missing), ("tags", MarkerState::Unknown), unknown, unknown];
        let told = tallies(&report, items);
        assert_eq!(told.get("tags"), Some(&Tally { done: 1, missing: 1, unsure: 0, total: 3 }));
        assert_eq!(told.get("exports"), Some(&Tally { done: 0, missing: 0, unsure: 2, total: 2 }));
        let together = told.values().copied().fold(Tally::default(), Tally::and);
        assert_eq!((together.in_words(), together.left(), together.open()), ("at least 1 of 5 done".to_string(), 4, 3));
    }
}
