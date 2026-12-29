//! The `mark` tables of `progress.toml`: what marking an item done or not done
//! writes into the save, where the item's own state does not say it all.
//!
//! - `done`, `undone`: the value for the item's own field. Without them the
//!   state's condition gives it (`MarkRule::default`).
//! - `with = [...]`: fields the game writes together with the item. One is named
//!   by its path (`field`), as a field of the item's own array element
//!   (`sibling`), or as a field of the element that holds a value (`array`,
//!   `where`, `field`). It is set (`done`, `undone`), moved (`add`), or holds the
//!   number of the item's own field a second time (`same = true`). With
//!   `all = true` it is written when the last item of a group is done, and taken
//!   back when they no longer all are. The items with the same list of such
//!   entries are a group.
//! - `min`, `max`, `otherwise` beside `same`: the numbers that are a number of the
//!   item, and what every other one stands for. Where the field holds such a one,
//!   neither of the two is written.
//! - `list = { slots, count }`: for a `contains` state, every place of the list
//!   and the field that says how many of them are used.
//! - `needs = { field, equals | at_least | bit, reason }`: what has to be so
//!   before the item can be marked done.
//! - `never = "..."`: the item is not marked, and this is why. `never_undone`
//!   says it for "not done" alone.
//! - `by_hand = "stops"`, `"risky"` or `"note"`: how much it matters when an edit
//!   of a field of the save does what `never`, `never_undone` or `needs` speak
//!   against. It is risky when nothing is said.

use crate::prelude::*;
use super::change_check::FindingLevel;
use super::save_fields::ElementIndexKey;
use super::state::{ConditionValue, ElementKey, ItemState, StateCondition};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MarkSchema
{
    done: Option<ConditionValue>,
    undone: Option<ConditionValue>,
    #[serde(default)]
    with: Vec<LinkedSchema>,
    list: Option<MarkList>,
    needs: Option<NeedSchema>,
    never: Option<String>,
    never_undone: Option<String>,
    by_hand: Option<FindingLevel>,
}

/// A reason as it stands inside a sentence of the program's.
fn as_clause(reason: &str) -> String
{
    return reason.trim_end().trim_end_matches('.').to_string();
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NeedSchema
{
    field: String,
    equals: Option<ConditionValue>,
    at_least: Option<ConditionValue>,
    bit: Option<u8>,
    reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkedSchema
{
    field: Option<String>,
    sibling: Option<String>,
    array: Option<String>,
    #[serde(rename = "where")]
    element: Option<LinkedElement>,
    done: Option<ConditionValue>,
    undone: Option<ConditionValue>,
    add: Option<ConditionValue>,
    #[serde(default)]
    same: bool,
    min: Option<ConditionValue>,
    max: Option<ConditionValue>,
    otherwise: Option<String>,
    #[serde(default)]
    all: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkedElement
{
    field: String,
    equals: ConditionValue,
}

/// The places of a list whose length is a field of its own.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MarkList
{
    pub(super) slots: String,
    pub(super) count: String,
}

/// How an item is marked in the save.
#[derive(Clone, Debug, Default)]
pub(crate) struct MarkRule
{
    pub(super) done: Option<ConditionValue>,
    pub(super) undone: Option<ConditionValue>,
    pub(super) with: Vec<LinkedWrite>,
    pub(super) list: Option<MarkList>,
    pub(super) needs: Option<MarkNeed>,
    pub(super) never: Option<String>,
    pub(super) never_undone: Option<String>,
    by_hand: Option<FindingLevel>,
}

/// What has to be so in the save before an item can be marked done.
#[derive(Clone, Debug)]
pub(super) struct MarkNeed
{
    pub(super) field: String,
    pub(super) condition: StateCondition,
    pub(super) reason: String,
}

/// A field the game writes together with an item.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LinkedWrite
{
    pub(super) target: LinkedField,
    pub(super) value: LinkedValue,
    /// Written once for all the items that carry it, with the last of them.
    pub(super) all: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum LinkedField
{
    Path(String),
    /// A field of the item's own array element.
    Sibling(String),
    /// A field of the element whose `key_field` holds `key`, or the element.
    Element
    {
        array: String,
        key_field: String,
        key: ElementKey,
        field: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum LinkedValue
{
    Set { done: Option<ConditionValue>, undone: Option<ConditionValue> },
    /// Added when the item is done, taken off when it no longer is.
    Add(ConditionValue),
    /// The number of the item's own field, which the save keeps twice. Without a
    /// range, every number is one of the item.
    Same(Option<OwnNumbers>),
}

/// The numbers that say how far an item is. The game can keep other things in the
/// same field: that somebody has left, or is dead.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct OwnNumbers
{
    min: f64,
    max: f64,
    /// What a number outside of them stands for.
    otherwise: String,
}

impl OwnNumbers
{
    /// What `value` stands for, unless it is a number of the item.
    pub(super) fn other_meaning(&self, value: &serde_json::Value) -> Option<&str>
    {
        let is_own = value.as_f64().is_some_and(|value| return (self.min..=self.max).contains(&value));
        return (!is_own).then_some(self.otherwise.as_str());
    }

    /// The range, as it stands inside a sentence.
    pub(super) fn in_words(&self) -> String
    {
        return format!("from {} to {}", self.min, self.max);
    }
}

impl MarkRule
{
    /// The value declared for one direction.
    pub(super) fn declared(&self, done: bool) -> Option<&ConditionValue>
    {
        return if done { self.done.as_ref() } else { self.undone.as_ref() };
    }

    /// Why the item is not marked done, or not done, whatever the save says.
    pub(super) fn refusal(&self, done: bool) -> Option<&str>
    {
        return self.never.as_ref().or(self.never_undone.as_ref().filter(|_| return !done)).map(String::as_str);
    }

    /// How much it matters when an edited field does what the rule speaks against.
    pub(super) fn by_hand(&self) -> FindingLevel
    {
        return self.by_hand.unwrap_or(FindingLevel::Risky);
    }

    /// The arrays the linked fields are searched in.
    pub(super) fn searched_arrays(&self) -> impl Iterator<Item = ElementIndexKey<'_>>
    {
        return self.with.iter().filter_map(|write| match &write.target
        {
            LinkedField::Element { array, key_field, .. } => Some((array.as_str(), Some(key_field.as_str()))),
            LinkedField::Path(_) | LinkedField::Sibling(_) => None,
        });
    }

    /// Whether the rule fits the way the item's state is stored.
    pub(super) fn check(&self, category: &str, state: Option<&ItemState>) -> Result<(), AppError>
    {
        let is_list = matches!(state, Some(ItemState::Contains { .. }));
        if self.list.is_some() && !is_list
        {
            return Err(invalid(category, "`list` belongs to an item with a `contains` state"));
        }
        if is_list && (self.done.is_some() || self.undone.is_some())
        {
            return Err(invalid(category, "a `contains` state has no field of its own for `done` and `undone`"));
        }
        let has_element = match state
        {
            Some(ItemState::Element(_) | ItemState::Handle(_)) => true,
            Some(ItemState::Field { path, .. } | ItemState::Exceeds { path, .. }) => super::item_fields::record_of(path).is_some_and(|of| return of != path),
            Some(ItemState::Contains { .. } | ItemState::Sum { .. } | ItemState::AnyOf(_)) | None => false,
        };
        let has_sibling = self.with.iter().any(|write| return matches!(write.target, LinkedField::Sibling(_)));
        if has_sibling && !has_element
        {
            return Err(invalid(category, "`sibling` needs an item whose state is in an array element"));
        }
        let has_same = self.with.iter().any(|write| return matches!(write.value, LinkedValue::Same(_)));
        let has_number = matches!(state, Some(ItemState::Field { condition, .. }) if condition.bit.is_none());
        if has_same && !has_number
        {
            return Err(invalid(category, "`same` needs an item whose state is the value of one field, and not a bit of it"));
        }
        return Ok(());
    }
}

impl MarkSchema
{
    pub(super) fn resolve(&self, category: &str) -> Result<MarkRule, AppError>
    {
        let says_how = self.done.is_some() || self.undone.is_some() || !self.with.is_empty() || self.list.is_some();
        if self.never_undone.as_ref().is_some_and(String::is_empty) || (self.never_undone.is_some() && self.undone.is_some())
        {
            return Err(invalid(category, "`never_undone` needs a reason and takes no `undone`"));
        }
        if let Some(reason) = &self.never
        {
            if reason.is_empty() || says_how || self.needs.is_some() || self.never_undone.is_some()
            {
                return Err(invalid(category, "`never` needs a reason and takes no other key"));
            }
        }
        else if !says_how && self.needs.is_none() && self.never_undone.is_none()
        {
            return Err(invalid(category, "is empty"));
        }
        if self.by_hand.is_some() && self.never.is_none() && self.never_undone.is_none() && self.needs.is_none()
        {
            return Err(invalid(category, "`by_hand` stands beside `never`, `never_undone` or `needs`"));
        }
        if self.list.as_ref().is_some_and(|list| return list.slots.is_empty() || list.count.is_empty())
        {
            return Err(invalid(category, "`list` needs `slots` and `count`"));
        }
        return Ok(MarkRule {
            done: self.done.clone(),
            undone: self.undone.clone(),
            with: self.with.iter().map(|write| return write.resolve(category)).collect::<Result<_, _>>()?,
            list: self.list.clone(),
            needs: self.needs.as_ref().map(|need| return need.resolve(category)).transpose()?,
            never: self.never.as_deref().map(as_clause),
            never_undone: self.never_undone.as_deref().map(as_clause),
            by_hand: self.by_hand,
        });
    }
}

impl NeedSchema
{
    fn resolve(&self, category: &str) -> Result<MarkNeed, AppError>
    {
        let has_both = self.equals.is_some() && self.at_least.is_some();
        if self.field.is_empty() || self.reason.is_empty() || has_both || self.bit.is_some_and(|bit| return bit >= 63)
        {
            return Err(invalid(category, "`needs` takes `field`, one condition and the `reason`"));
        }
        return Ok(MarkNeed {
            field: self.field.clone(),
            condition: StateCondition { equals: self.equals.clone(), at_least: self.at_least.clone(), at_most: None, bit: self.bit },
            reason: self.reason.clone(),
        });
    }
}

impl LinkedSchema
{
    fn resolve(&self, category: &str) -> Result<LinkedWrite, AppError>
    {
        let target = match (&self.field, &self.sibling, &self.array, &self.element)
        {
            (Some(path), None, None, None) if !path.is_empty() => LinkedField::Path(path.clone()),
            (None, Some(name), None, None) if !name.is_empty() => LinkedField::Sibling(name.clone()),
            (field, None, Some(array), Some(element)) if !array.is_empty() && !element.field.is_empty() =>
            {
                LinkedField::Element {
                    array: array.clone(),
                    key_field: element.field.clone(),
                    key: ElementKey::new(&element.equals)
                        .ok_or_else(|| return invalid(category, "`where` cannot compare a float"))?,
                    field: field.clone(),
                }
            }
            _ =>
            {
                return Err(invalid(
                    category,
                    "`with` names a field by `field`, by `sibling`, or by `array` and `where`",
                ));
            }
        };
        let numbers = self.own_numbers(category)?;
        let value = match (&self.add, self.done.is_some() || self.undone.is_some(), self.same)
        {
            (Some(add @ (ConditionValue::Integer(_) | ConditionValue::Float(_))), false, false) => LinkedValue::Add(add.clone()),
            (None, true, false) => LinkedValue::Set { done: self.done.clone(), undone: self.undone.clone() },
            (None, false, true) => LinkedValue::Same(numbers),
            _ =>
            {
                return Err(invalid(
                    category,
                    "`with` needs one of `add`, a number, `same = true`, `done` or `undone`",
                ));
            }
        };
        if self.all && matches!(target, LinkedField::Sibling(_))
        {
            return Err(invalid(category, "`all` is about several items, so it takes no `sibling`"));
        }
        if self.all && self.same
        {
            return Err(invalid(category, "`all` is about several items, so it takes no `same`"));
        }
        return Ok(LinkedWrite { target, value, all: self.all });
    }

    fn own_numbers(&self, category: &str) -> Result<Option<OwnNumbers>, AppError>
    {
        let wrong = || return invalid(category, "`min`, `max` and `otherwise` stand together, beside `same`");
        return match (&self.min, &self.max, &self.otherwise)
        {
            (None, None, None) => Ok(None),
            (Some(min), Some(max), Some(otherwise)) if self.same && !otherwise.is_empty() =>
            {
                let (min, max) = (min.as_f64().ok_or_else(wrong)?, max.as_f64().ok_or_else(wrong)?);
                if min > max
                {
                    return Err(invalid(category, "`min` is above `max`"));
                }
                Ok(Some(OwnNumbers { min, max, otherwise: as_clause(otherwise) }))
            }
            _ => Err(wrong()),
        };
    }
}

fn invalid(category: &str, reason: &str) -> AppError
{
    return AppError::Usage(format!("progress.toml category `{category}` `mark` {reason}"));
}
