//! Items that the game counts up to, such as ten gang wars or so many dollars of
//! loot: how far a save is with them.

use crate::prelude::*;
use super::achievements::whole;
use super::element_state::ElementState;
use super::save_fields::SaveFields;
use super::state::{ItemState, sum_of};
use super::state_schema::{StateSchema, resolve_amount_state};
use super::steps::ItemSteps;

/// `amount` of an item, or of a category for all of its items.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AmountSchema
{
    /// What is counted: `gang wars won`, or `%`.
    called: String,
    /// Holds how much there is. Without it, that is the field of the item's state.
    field: Option<String>,
    /// How much it takes. Without it, that is the `at_least` of the item's state.
    of: Option<u64>,
    /// The field means that only while this holds, such as once somebody was met.
    when: Option<StateSchema>,
}

#[derive(Clone, Debug)]
pub(super) struct AmountSpec
{
    called: String,
    held: Held,
    of: u64,
    when: Option<ItemState>,
}

/// Where a save has how much there is.
#[derive(Clone, Debug)]
enum Held
{
    Field(String),
    /// In several fields that count together.
    Sum(Vec<String>),
    /// In the records that are found by a value they hold.
    Element(ElementState),
}

impl AmountSchema
{
    pub(super) fn resolve(&self, state: Option<&ItemState>) -> Result<AmountSpec, String>
    {
        if self.called.trim().is_empty()
        {
            return Err("`amount` needs `called`, the words for what is counted".to_string());
        }
        let (held, wanted) = match state
        {
            Some(ItemState::Field { path, condition }) => (Some(Held::Field(path.clone())), condition.threshold()),
            Some(ItemState::Element(element)) if element.condition.threshold().is_some() =>
            {
                (Some(Held::Element(element.clone())), element.condition.threshold())
            }
            Some(ItemState::Sum { paths, at_least }) => (Some(Held::Sum(paths.clone())), Some(*at_least)),
            _ => (None, None),
        };
        let own = self.field.clone().map(Held::Field);
        return Ok(AmountSpec {
            called: self.called.clone(),
            held: own.or(held).ok_or("`amount` needs a `field`, as the state of the item is not that of one field")?,
            when: self.when.as_ref().map(resolve_amount_state).transpose().map_err(|error| return error.to_string())?,
            of: self.of.or(wanted).filter(|of| return *of > 1).ok_or("`amount` needs `of`, how much it takes, or a state with `at_least`")?,
        });
    }
}

impl AmountSpec
{
    /// The save has come so far that the figure says something.
    pub(super) fn is_told(&self, fields: &SaveFields<'_>) -> bool
    {
        return self.when.as_ref().is_none_or(|when| return when.evaluate(fields) == Some(true));
    }

    /// Nothing when the save does not have the field, and nothing for a figure beyond
    /// what it takes: the item would be done, so the field says something else, as
    /// one does that holds -100 for who has left and that is read without a sign.
    pub(super) fn read(&self, fields: &SaveFields<'_>) -> Option<ItemSteps>
    {
        if !self.is_told(fields)
        {
            return None;
        }
        let number = match &self.held
        {
            Held::Field(path) => fields.value(path)?.as_f64(),
            Held::Sum(paths) => sum_of(paths, fields),
            Held::Element(element) => element.number(fields),
        };
        let held = whole(number?);
        if held > self.of
        {
            return None;
        }
        let [done, count] = [held, self.of].map(usize::try_from);
        return Some(ItemSteps { called: self.called.clone(), done: done.ok()?, count: count.ok()?, next: None });
    }
}

#[cfg(test)]
mod tests;
