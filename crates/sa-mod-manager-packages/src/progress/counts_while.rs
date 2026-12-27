//! Items that a save can hold before the player had a part in it: a district
//! that belongs to the player's gang in a new game, long before districts can
//! be fought over. `counts_while` names the field that tells when they count.

use crate::prelude::*;
use super::save_fields::SaveFields;
use super::save_states::SaveStates;
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::ConditionValue;

/// `counts_while = { field = "<path>", equals = <value>, note = "<why not yet>" }`:
/// while the field holds another value, no item of the category counts as done.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountsWhile
{
    field: String,
    equals: ConditionValue,
    note: String,
}

impl CountsWhile
{
    /// What is wrong with the rule of a category, if anything is.
    pub(super) fn check(&self, counts_toward_game_percent: bool) -> Result<(), String>
    {
        if self.field.is_empty() || self.note.trim().is_empty()
        {
            return Err("needs a `field` and a `note` in `counts_while`".to_string());
        }
        // The points must add up to the game's own figure, which knows no such rule.
        if counts_toward_game_percent
        {
            return Err("cannot have `counts_while` beside `counts_toward_game_percent`".to_string());
        }
        return Ok(());
    }

    /// Why nothing of the category counts in this save. Nothing where it does.
    pub(super) fn why_not(&self, fields: &SaveFields<'_>) -> Option<String>
    {
        return match fields.value(&self.field)
        {
            Some(value) if self.equals.matches(value) => None,
            Some(_) => Some(self.note.clone()),
            None => Some(format!("the save does not hold `{}`", self.field)),
        };
    }

    /// Take back what the save holds without counting.
    pub(super) fn hold_back(&self, read: &mut SaveStates, fields: &SaveFields<'_>)
    {
        let Some(note) = self.why_not(fields) else
        {
            return;
        };
        let held = read.states.iter().filter(|state| return **state == Some(true)).count().max(read.count.unwrap_or(0));
        for state in read.states.iter_mut().filter(|state| return state.is_some())
        {
            *state = Some(false);
        }
        read.count = read.count.map(|_| return 0);
        read.not_counted = (held > 0).then(|| return format!("the save holds {held} that do not count yet: {note}"));
    }
}

impl ProgressCategory
{
    /// Why nothing of the category counts in this save, or can be marked in it.
    pub(super) fn why_not_counted(&self, fields: &SaveFields<'_>) -> Option<String>
    {
        return self.counts_while.as_ref()?.why_not(fields);
    }
}

impl ProgressLayout
{
    /// The checklist of what the save holds, whether it counts yet or not.
    pub(super) fn counting_always(&self) -> Self
    {
        let mut always = self.clone();
        for category in &mut always.categories
        {
            category.counts_while = None;
        }
        return always;
    }
}
