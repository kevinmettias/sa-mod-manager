//! The `state` tables of `progress.toml` (G8), resolved to one state per item
//! when the data loads.
//!
//! - `{ field }`, `{ array, first, field }`: a value by path, or the array
//!   element at the item's place, tested by `equals`, `at_least`, `at_most` or `bit`.
//! - `{ field, exceeds = [...] }`: greater than the sum of the other fields.
//! - `{ sum = [...], at_least }`: the fields together come to so much.
//! - `{ array, where = { field, equals }, field }`: the one element that holds a
//!   value. A category whose items hold consecutive numbers gives `first`.
//! - the same with `gone = true`: done when no such element meets the condition.
//! - `where = { field, any = [...] }`: done when any element that holds one of
//!   the values meets the condition, and missing when none does.
//! - `where = { array, ... }`: the values are in a second array, place for place.
//! - `{ array, contains }`: done when the array holds the value.
//! - `{ handles, first, into, generation, removed }`: done when the stored
//!   handle no longer names a live element.
//! - `{ any_of = [...] }`: done when any of the states in the list is.
//! - `{ count_field }`: the save has only a count. With `in_order = true` the
//!   items are numbered as they are done, so the first ones are done. `order` names an array
//!   of the save with the number of the item at each place, and the first of those are done.
//!   Where a save does not have it, only the count is known. `verify_count`
//!   beside another form names the save's own count, which checks and completes
//!   the states.
//! - `{ by_hand = true }`: the save does not record the items. Every item is
//!   unknown in every save, and the user keeps their own mark for each. It is
//!   the whole state of a category, and takes no other key.

use crate::prelude::*;
use super::element_state::{ElementSearch, ElementState};
use super::save_fields::element_path;
use super::state::{ConditionValue, DoneOrder, ElementKey, HandleState, ItemState, StateCondition, StateSpec};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StateSchema
{
    field: Option<String>,
    array: Option<String>,
    first: Option<usize>,
    count_field: Option<String>,
    /// The items of a `count_field` state are numbered in the order they are done.
    #[serde(default)]
    in_order: bool,
    /// The save has the order in which the items of a `count_field` state are done.
    order: Option<DoneOrder>,
    verify_count: Option<String>,
    equals: Option<ConditionValue>,
    at_least: Option<ConditionValue>,
    at_most: Option<ConditionValue>,
    bit: Option<u8>,
    exceeds: Option<Vec<String>>,
    /// The fields that count together towards `at_least`.
    sum: Option<Vec<String>>,
    #[serde(rename = "where")]
    element: Option<ElementSchema>,
    /// The element found by `where` is the item while it is still to be had.
    #[serde(default)]
    gone: bool,
    contains: Option<ConditionValue>,
    handles: Option<String>,
    into: Option<String>,
    generation: Option<String>,
    removed: Option<RemovedSchema>,
    /// Several states, of which one is enough.
    any_of: Option<Vec<StateSchema>>,
    /// The save does not record the items: the user marks each one by hand.
    by_hand: Option<bool>,
}

/// The value that names the array element to read: `equals` or `any` for one
/// item, or `first` for a category whose items hold consecutive numbers. The
/// value is in `field` of the element, or at the same place of `array`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElementSchema
{
    array: Option<String>,
    field: Option<String>,
    equals: Option<ConditionValue>,
    any: Option<Vec<ConditionValue>>,
    first: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RemovedSchema
{
    field: String,
    equals: Option<ConditionValue>,
    at_least: Option<ConditionValue>,
    bit: Option<u8>,
}

/// Resolve a category's declared state, and any state declared on an item, to
/// one state per item.
pub(super) fn resolve_states(
    category_id: &str,
    category_state: Option<&StateSchema>,
    item_states: &[Option<StateSchema>],
) -> Result<StateSpec, AppError>
{
    if let Some(state) = category_state
        && let Some(by_hand) = state.by_hand
    {
        if !by_hand
        {
            return Err(invalid(category_id, "state `by_hand` is `true` when the save does not record the items"));
        }
        if state.declares_item_state() || state.count_field.is_some() || state.in_order || state.order.is_some()
        {
            return Err(invalid(category_id, "`by_hand` takes no other key"));
        }
        if item_states.iter().any(Option::is_some)
        {
            return Err(invalid(category_id, "a `by_hand` state takes no item state"));
        }
        return Ok(StateSpec::ByHand);
    }
    if let Some(state) = category_state
        && let Some(count_field) = &state.count_field
    {
        if state.declares_item_state() || item_states.iter().any(Option::is_some)
        {
            return Err(invalid(category_id, "count_field state takes no other state keys"));
        }
        if state.in_order && state.order.is_some()
        {
            return Err(invalid(category_id, "the items are done `in_order`, or in an `order` of the save, and not both"));
        }
        return Ok(StateSpec::Count {
            field: non_empty(category_id, "count_field", count_field)?,
            in_order: state.in_order,
            order: state.order.clone(),
        });
    }
    if category_state.into_iter().chain(item_states.iter().flatten()).any(|state| return state.in_order || state.order.is_some())
    {
        return Err(invalid(category_id, "`in_order` and `order` belong to a `count_field` state"));
    }
    let mut states = Vec::with_capacity(item_states.len());
    for (index, item_state) in item_states.iter().enumerate()
    {
        let resolved = if let Some(state) = item_state
        {
            if state.verify_count.is_some() || state.count_field.is_some()
            {
                return Err(invalid(category_id, "counts belong to the category's state"));
            }
            if state.element.as_ref().is_some_and(|element| return element.first.is_some())
            {
                return Err(invalid(
                    category_id,
                    "`where.first` numbers every item, so it belongs to the category's state",
                ));
            }
            resolve_item_state(category_id, state, 0)?
        }
        else
        {
            let Some(state) = category_state else
            {
                return Err(invalid(category_id, "has an item without a state"));
            };
            let names_one_item = state
                .element
                .as_ref()
                .is_some_and(|element| return element.equals.is_some() || element.any.is_some());
            if names_one_item || state.contains.is_some()
            {
                return Err(invalid(
                    category_id,
                    "`where.equals`, `where.any` and `contains` name one item, so they belong to that item's state",
                ));
            }
            resolve_item_state(category_id, state, index)?
        };
        states.push(resolved);
    }
    let verify_count = category_state
        .and_then(|state| state.verify_count.as_ref())
        .map(|path| non_empty(category_id, "verify_count", path))
        .transpose()?;
    return Ok(StateSpec::PerItem {
        states,
        verify_count,
    });
}

/// What the owner of a state is called by when it is an event of the story.
const EVENT_PREFIX: &str = "event/";

/// The state of one event of the story, which is no item of a category.
pub(super) fn resolve_event_state(event: &str, state: &StateSchema) -> Result<ItemState, AppError>
{
    return resolve_item_state(&format!("{EVENT_PREFIX}{event}"), state, 0);
}

/// The state that decides whether the amount of an item is told.
pub(super) fn resolve_amount_state(state: &StateSchema) -> Result<ItemState, AppError>
{
    return resolve_item_state("amount", state, 0);
}

fn resolve_item_state(
    category_id: &str,
    state: &StateSchema,
    index: usize,
) -> Result<ItemState, AppError>
{
    if state.by_hand.is_some()
    {
        return Err(invalid(category_id, "`by_hand` belongs to the category's state"));
    }
    let condition = StateCondition {
        equals: state.equals.clone(),
        at_least: state.at_least.clone(),
        at_most: state.at_most.clone(),
        bit: state.bit,
    };
    validate_condition(category_id, &condition)?;
    if let Some(states) = &state.any_of
    {
        let alone = StateSchema { any_of: None, ..state.clone() };
        if alone.declares_item_state() || states.len() < 2 || states.iter().any(StateSchema::belongs_to_category)
        {
            return Err(invalid(category_id, "`any_of` needs two states or more of an item, and takes no other key"));
        }
        let states = states.iter().map(|state| return resolve_item_state(category_id, state, index)).collect::<Result<_, _>>()?;
        return Ok(ItemState::AnyOf(states));
    }
    if let Some(paths) = &state.sum
    {
        return resolve_sum_state(category_id, state, &condition, paths);
    }
    let element = state
        .first
        .unwrap_or(0)
        .checked_add(index)
        .ok_or_else(|| invalid(category_id, "state `first` is too large"))?;
    if let Some(handles) = &state.handles
    {
        return resolve_handle_state(category_id, state, handles, element);
    }
    if state.into.is_some() || state.generation.is_some() || state.removed.is_some()
    {
        return Err(invalid(
            category_id,
            "`into`, `generation` and `removed` belong to a `handles` state",
        ));
    }
    if state.element.is_some() || state.contains.is_some()
    {
        return resolve_search_state(category_id, state, condition, index);
    }
    if state.gone
    {
        return Err(invalid(category_id, "`gone` belongs to a `where` state"));
    }
    if let Some(array) = &state.array
    {
        if state.exceeds.is_some()
        {
            return Err(invalid(category_id, "`exceeds` belongs to a `field` state"));
        }
        let array = non_empty(category_id, "array", array)?;
        let subfield = state
            .field
            .as_ref()
            .map(|subfield| return non_empty(category_id, "field", subfield))
            .transpose()?;
        return Ok(ItemState::Field {
            path: element_path(&array, element, subfield.as_deref()),
            condition,
        });
    }
    if state.first.is_some()
    {
        return Err(invalid(category_id, "`first` belongs to an `array` or `handles` state"));
    }
    let Some(path) = &state.field else
    {
        return Err(invalid(
            category_id,
            "state needs `field`, `array`, `handles` or `count_field`",
        ));
    };
    let path = non_empty(category_id, "field", path)?;
    if let Some(others) = &state.exceeds
    {
        if state.declares_condition() || others.is_empty()
        {
            return Err(invalid(
                category_id,
                "`exceeds` needs at least one field and takes no other condition",
            ));
        }
        return Ok(ItemState::Exceeds {
            path,
            others: others.clone(),
        });
    }
    return Ok(ItemState::Field { path, condition });
}

/// A state of several fields that count together.
fn resolve_sum_state(
    category_id: &str,
    state: &StateSchema,
    condition: &StateCondition,
    paths: &[String],
) -> Result<ItemState, AppError>
{
    let alone = StateSchema { sum: None, at_least: None, ..state.clone() };
    let (Some(at_least), false, true) = (condition.threshold(), alone.declares_item_state(), paths.len() > 1) else
    {
        return Err(invalid(category_id, "`sum` needs two fields or more and an `at_least` above 0, and takes no other key"));
    };
    let paths = paths.iter().map(|path| return non_empty(category_id, "sum", path)).collect::<Result<_, _>>()?;
    return Ok(ItemState::Sum { paths, at_least });
}

/// A state that finds its array element by value and not by position.
fn resolve_search_state(
    category_id: &str,
    state: &StateSchema,
    condition: StateCondition,
    index: usize,
) -> Result<ItemState, AppError>
{
    let Some(array) = &state.array else
    {
        return Err(invalid(category_id, "`where` and `contains` belong to an `array` state"));
    };
    let array = non_empty(category_id, "array", array)?;
    if state.first.is_some() || state.exceeds.is_some()
    {
        return Err(invalid(
            category_id,
            "`where` and `contains` find an element by value and take no `first` or `exceeds`",
        ));
    }
    let key = |value: &ConditionValue| {
        return ElementKey::new(value).ok_or_else(|| {
            return invalid(category_id, "`where` and `contains` cannot compare a float");
        });
    };
    if let Some(value) = &state.contains
    {
        if state.element.is_some() || state.field.is_some() || state.gone || state.declares_condition()
        {
            return Err(invalid(category_id, "`contains` takes only `array`"));
        }
        return Ok(ItemState::Contains {
            array,
            value: key(value)?,
        });
    }
    let Some(element) = &state.element else
    {
        return Err(invalid(category_id, "`where` or `contains` is missing"));
    };
    if element.array.is_none() && (element.field.is_none() || state.field.is_none())
    {
        return Err(invalid(
            category_id,
            "`where` needs its own `field` and the `field` to read, or a second `array`",
        ));
    }
    let search = match (&element.equals, &element.any, element.first)
    {
        (Some(equals), None, None) if state.gone => ElementSearch::Gone(key(equals)?),
        (Some(equals), None, None) => ElementSearch::One(key(equals)?),
        (None, Some(values), None) if !values.is_empty() && !state.gone =>
        {
            ElementSearch::Any(values.iter().map(key).collect::<Result<_, _>>()?)
        }
        (None, None, Some(first)) =>
        {
            let number = i64::try_from(index)
                .ok()
                .and_then(|index| return first.checked_add(index))
                .ok_or_else(|| return invalid(category_id, "`where.first` is too large"))?;
            let key = key(&ConditionValue::Integer(number))?;
            if state.gone { ElementSearch::Gone(key) } else { ElementSearch::One(key) }
        }
        _ =>
        {
            return Err(invalid(
                category_id,
                "`where` needs one of `equals`, `any` (some values, without `gone`) and `first`",
            ));
        }
    };
    let optional = |name: &str, text: &Option<String>| {
        return text.as_ref().map(|text| return non_empty(category_id, name, text)).transpose();
    };
    return Ok(ItemState::Element(ElementState {
        array,
        field: optional("field", &state.field)?,
        key_array: optional("where.array", &element.array)?,
        key_field: optional("where.field", &element.field)?,
        search,
        condition,
    }));
}

fn resolve_handle_state(
    category_id: &str,
    state: &StateSchema,
    handles: &str,
    element: usize,
) -> Result<ItemState, AppError>
{
    if state.array.is_some()
        || state.field.is_some()
        || state.exceeds.is_some()
        || state.element.is_some()
        || state.gone
        || state.contains.is_some()
        || state.declares_condition()
    {
        return Err(invalid(
            category_id,
            "handles state takes `first`, `into`, `generation` and `removed` only",
        ));
    }
    let (Some(into), Some(generation), Some(removed)) =
        (&state.into, &state.generation, &state.removed)
    else
    {
        return Err(invalid(
            category_id,
            "handles state needs `into`, `generation` and `removed`",
        ));
    };
    let handles = non_empty(category_id, "handles", handles)?;
    let condition = StateCondition {
        equals: removed.equals.clone(),
        at_least: removed.at_least.clone(),
        at_most: None,
        bit: removed.bit,
    };
    validate_condition(category_id, &condition)?;
    return Ok(ItemState::Handle(HandleState {
        handle: element_path(&handles, element, None),
        into: non_empty(category_id, "into", into)?,
        generation: non_empty(category_id, "generation", generation)?,
        removed_field: non_empty(category_id, "removed.field", &removed.field)?,
        removed: condition,
    }));
}

impl StateSchema
{
    /// Whether a key of the state speaks for the whole category.
    fn belongs_to_category(&self) -> bool
    {
        let counts_up = self.element.as_ref().is_some_and(|element| return element.first.is_some());
        return self.count_field.is_some() || self.verify_count.is_some() || self.in_order || counts_up;
    }

    fn declares_condition(&self) -> bool
    {
        return self.equals.is_some() || self.at_least.is_some() || self.at_most.is_some() || self.bit.is_some();
    }

    fn declares_item_state(&self) -> bool
    {
        return self.array.is_some()
            || self.field.is_some()
            || self.first.is_some()
            || self.verify_count.is_some()
            || self.exceeds.is_some()
            || self.sum.is_some()
            || self.any_of.is_some()
            || self.element.is_some()
            || self.gone
            || self.contains.is_some()
            || self.handles.is_some()
            || self.into.is_some()
            || self.generation.is_some()
            || self.removed.is_some()
            || self.declares_condition();
    }
}

fn validate_condition(category_id: &str, condition: &StateCondition) -> Result<(), AppError>
{
    if condition.equals.is_some() && (condition.at_least.is_some() || condition.at_most.is_some())
    {
        return Err(invalid(category_id, "state cannot set `equals` beside `at_least` or `at_most`"));
    }
    if condition.bit.is_some_and(|bit| bit >= 64)
    {
        return Err(invalid(category_id, "state `bit` must be below 64"));
    }
    return Ok(());
}

fn non_empty(category_id: &str, key: &str, text: &str) -> Result<String, AppError>
{
    if text.is_empty()
    {
        return Err(invalid(category_id, &format!("state `{key}` is empty")));
    }
    return Ok(text.to_string());
}

fn invalid(category_id: &str, reason: &str) -> AppError
{
    let owner = match category_id.strip_prefix(EVENT_PREFIX)
    {
        Some(event) => format!("story.toml event `{event}`"),
        None => format!("progress.toml category `{category_id}`"),
    };
    return AppError::Usage(format!("{owner} {reason}"));
}
