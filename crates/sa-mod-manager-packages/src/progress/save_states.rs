//! What one save says about the items of a category, checked against the counts
//! the save keeps itself.

use crate::prelude::*;
use super::save_fields::SaveFields;
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::StateSpec;

/// How much of a category the save tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Recorded
{
    /// Each item has its own state, which may be unknown.
    ByItem,
    /// Only how many are done: the rest are missing, but not which.
    AsCount,
    /// The count and the states contradict each other, so the items that the
    /// count leaves are unknown.
    Contradictory,
}

/// One category's item states as the save records them, before manual marks.
pub(super) struct SaveStates
{
    pub(super) states: Vec<Option<bool>>,
    /// The optional items, by index, that the save has no record of.
    pub(super) left_out: BTreeSet<usize>,
    /// The save's own count of done items, when the category names one.
    pub(super) count: Option<usize>,
    pub(super) recorded: Recorded,
    pub(super) unknown_reason: Option<String>,
    /// What the save holds that does not count yet, and why.
    pub(super) not_counted: Option<String>,
}

impl SaveStates
{
    /// No item of the category can be told, for one reason.
    pub(super) fn unknown(category: &ProgressCategory, reason: String) -> SaveStates
    {
        return SaveStates {
            states: vec![None; category.items.len()],
            left_out: BTreeSet::new(),
            count: None,
            recorded: Recorded::ByItem,
            unknown_reason: Some(reason),
            not_counted: None,
        };
    }

    /// How many items the checklist of this save has: all but those left out.
    pub(super) fn listed(&self) -> usize
    {
        return self.states.len().saturating_sub(self.left_out.len());
    }

    /// How many items are done, and how many are unknown.
    fn tally(&self) -> (usize, usize)
    {
        let done = self.states.iter().filter(|state| return **state == Some(true)).count();
        let unknown = self.states.iter().filter(|state| return state.is_none()).count();
        return (done, unknown.saturating_sub(self.left_out.len()));
    }

    /// Give every unknown item the same state.
    fn settle_unknown(&mut self, done: bool)
    {
        for (index, state) in self.states.iter_mut().enumerate()
        {
            if state.is_none() && !self.left_out.contains(&index)
            {
                *state = Some(done);
            }
        }
    }
}

/// The states of a category as they count.
pub(super) fn save_states(
    category: &ProgressCategory,
    fields: &SaveFields<'_>,
) -> SaveStates
{
    let mut read = held_states(category, fields);
    if let Some(rule) = &category.counts_while
    {
        rule.hold_back(&mut read, fields);
    }
    return read;
}

/// The states of a category as the save holds them.
fn held_states(
    category: &ProgressCategory,
    fields: &SaveFields<'_>,
) -> SaveStates
{
    let total = category.items.len();
    let (states, verify_count) = match &category.state
    {
        StateSpec::Count { field, in_order, order } =>
        {
            let count = stored_count(fields, field).map(|count| return count.min(total));
            let ordered = order.as_ref().zip(count).and_then(|(order, count)| return order.done(fields, count, total));
            if let Some(done) = ordered
            {
                return SaveStates {
                    states: done.into_iter().map(Some).collect(),
                    left_out: BTreeSet::new(),
                    count,
                    recorded: Recorded::ByItem,
                    unknown_reason: None,
                    not_counted: None,
                };
            }
            // No item done, or every item done, names them all in any order.
            if let Some(count) = count
                && (*in_order || count == 0 || count == total)
            {
                return SaveStates {
                    states: (0..total).map(|index| return Some(index < count)).collect(),
                    left_out: BTreeSet::new(),
                    count: Some(count),
                    recorded: Recorded::ByItem,
                    unknown_reason: None,
                    not_counted: None,
                };
            }
            return SaveStates {
                states: vec![None; total],
                left_out: BTreeSet::new(),
                count,
                recorded: Recorded::AsCount,
                unknown_reason: Some("the save stores only a count".to_string()),
                not_counted: None,
            };
        }
        StateSpec::PerItem { states, verify_count } => (states, verify_count),
        // The save has no word on any of them, and the user's own marks stand
        // apart from the save, so the reason here stays empty.
        StateSpec::ByHand =>
        {
            return SaveStates {
                states: vec![None; total],
                left_out: BTreeSet::new(),
                count: None,
                recorded: Recorded::ByItem,
                unknown_reason: None,
                not_counted: None,
            };
        }
    };
    let left_out = states
        .iter()
        .enumerate()
        .filter(|(index, state)| {
            return category.optional.contains(index) && state.has_no_record(fields);
        })
        .map(|(index, _)| return index)
        .collect();
    let read = SaveStates {
        states: states.iter().map(|state| return state.evaluate(fields)).collect(),
        left_out,
        count: None,
        recorded: Recorded::ByItem,
        unknown_reason: None,
        not_counted: None,
    };
    let count = verify_count
        .as_ref()
        .and_then(|field| return stored_count(fields, field));
    return match count
    {
        Some(count) => verified_states(read, count),
        None => read,
    };
}

/// Check the states against the save's own count of done items. A count that
/// only one reading can reach also settles the items the save does not name; a
/// count that no reading can reach means the states were misread.
fn verified_states(mut read: SaveStates, stored: usize) -> SaveStates
{
    // The game may count items that this checklist does not list.
    let count = stored.min(read.listed());
    let (done, unknown) = read.tally();
    let possible = done.saturating_add(unknown);
    read.count = Some(count);
    if !(done..=possible).contains(&count)
    {
        read.states = vec![None; read.states.len()];
        read.recorded = Recorded::Contradictory;
        read.unknown_reason = Some(format!(
            "the save counts {count} done, but {done} items read as done"
        ));
    }
    else if stored == done
    {
        read.settle_unknown(false);
    }
    else if stored == possible
    {
        read.settle_unknown(true);
    }
    else if unknown > 0
    {
        read.unknown_reason = Some(format!(
            "the save counts {stored} done, but names only {done} of them"
        ));
    }
    return read;
}

/// The done items that count toward the game's percentage must add up to the
/// game's own figure. When they do not, the save was written by a game whose
/// data this checklist does not describe, so none of those states are reported.
pub(super) fn withhold_unconfirmed_awards(
    progress: &ProgressLayout,
    fields: &SaveFields<'_>,
    evaluated: &mut [SaveStates],
) -> Option<String>
{
    let Some(points) = progress
        .game_percent_field
        .as_ref()
        .and_then(|path| return fields.value(path))
        .and_then(integer_from_value)
        .and_then(|value| return usize::try_from(value).ok())
    else
    {
        return None;
    };
    let mut done_total = 0usize;
    let mut unknown_total = 0usize;
    let mut counted = false;
    for (category, states) in progress.categories.iter().zip(evaluated.iter())
    {
        if !category.counts_toward_game_percent
        {
            continue;
        }
        counted = true;
        let (done, unknown) = states.tally();
        done_total = done_total.saturating_add(done);
        unknown_total = unknown_total.saturating_add(unknown);
    }
    if !counted || (done_total..=done_total.saturating_add(unknown_total)).contains(&points)
    {
        return None;
    }
    let doubt = format!("the game records {points} points of progress, but {done_total} read as done");
    for (category, states) in progress.categories.iter().zip(evaluated.iter_mut())
    {
        if category.counts_toward_game_percent
        {
            states.states = vec![None; category.items.len()];
            states.unknown_reason = Some(doubt.clone());
        }
    }
    return Some(doubt);
}

fn stored_count(fields: &SaveFields<'_>, path: &str) -> Option<usize>
{
    return fields
        .value(path)
        .and_then(integer_from_value)
        .and_then(|value| return usize::try_from(value).ok());
}

fn integer_from_value(value: &serde_json::Value) -> Option<i64>
{
    if let Some(integer) = value.as_i64()
    {
        return Some(integer);
    }
    if let Some(float) = value.as_f64()
    {
        if float.total_cmp(&float.round()) == std::cmp::Ordering::Equal
        {
            return float.to_string().parse::<i64>().ok();
        }
    }
    return None;
}
