//! Item states of the progress engine (G8): where an item's done state is read
//! from, one expression per item, and how it is evaluated against a save.

use crate::prelude::*;
use super::achievements::whole;
use super::element_state::{ElementSearch, ElementState};
use super::save_fields::{ElementIndexKey, ElementMatch, SaveFields, element_path};

/// A literal condition value declared in package data.
#[derive(Clone, Debug, PartialEq)]
pub enum ConditionValue
{
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
}

impl<'de> Deserialize<'de> for ConditionValue
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = toml::Value::deserialize(deserializer)?;
        return match value
        {
            toml::Value::Boolean(flag) => Ok(ConditionValue::Bool(flag)),
            toml::Value::Integer(number) => Ok(ConditionValue::Integer(number)),
            toml::Value::Float(number) => Ok(ConditionValue::Float(number)),
            toml::Value::String(text) => Ok(ConditionValue::String(text)),
            other =>
            {
                Err(serde::de::Error::custom(format!(
                    "expected a boolean, number or string, got {}",
                    other.type_str()
                )))
            }
        };
    }
}

impl ConditionValue
{
    pub fn matches(&self, value: &serde_json::Value) -> bool
    {
        return match self
        {
            ConditionValue::Bool(expected) => value.as_bool() == Some(*expected),
            ConditionValue::Integer(expected) =>
            {
                if value.as_i64() == Some(*expected)
                {
                    true
                }
                else
                {
                    value
                        .as_u64()
                        .and_then(|unsigned| i64::try_from(unsigned).ok())
                        == Some(*expected)
                }
            }
            ConditionValue::Float(expected) => value
                .as_f64()
                .is_some_and(|actual| actual.total_cmp(expected) == std::cmp::Ordering::Equal),
            ConditionValue::String(expected) => value.as_str() == Some(expected.as_str()),
        };
    }

    pub fn as_f64(&self) -> Option<f64>
    {
        return match self
        {
            ConditionValue::Integer(number) => number.to_string().parse::<f64>().ok(),
            ConditionValue::Float(number) => Some(*number),
            ConditionValue::Bool(_) | ConditionValue::String(_) => None,
        };
    }
}

/// A literal that names one array element: the value the element holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementKey(String);

impl ElementKey
{
    /// Fails for a float: two floats that print alike need not be equal, so one
    /// cannot name an element.
    pub(super) fn new(value: &ConditionValue) -> Option<ElementKey>
    {
        let json = match value
        {
            ConditionValue::Bool(flag) => serde_json::Value::from(*flag),
            ConditionValue::Integer(number) => serde_json::Value::from(*number),
            ConditionValue::String(text) => serde_json::Value::from(text.as_str()),
            ConditionValue::Float(_) => return None,
        };
        return Some(ElementKey(json.to_string()));
    }

    /// The value alone: a text without the quotes that JSON puts around it.
    fn as_plain_text(&self) -> String
    {
        let text = serde_json::from_str::<String>(&self.0);
        return text.unwrap_or_else(|_| return self.0.clone());
    }

    pub(super) fn as_json_text(&self) -> &str
    {
        return &self.0;
    }
}

/// The declared condition a field value must meet.
#[derive(Clone, Debug, Default)]
pub struct StateCondition
{
    pub equals: Option<ConditionValue>,
    pub(crate) at_least: Option<ConditionValue>,
    /// The most the value can be, for a record that is better the lower it is. Beside
    /// `at_least` it leaves out what stands there before there is a record, such as -1.
    pub(crate) at_most: Option<ConditionValue>,
    pub bit: Option<u8>,
}

impl StateCondition
{
    /// The whole number that `at_least` asks for.
    pub(super) fn threshold(&self) -> Option<u64>
    {
        return self.at_least.as_ref().and_then(ConditionValue::as_f64).filter(|number| return *number > 0.0).map(whole);
    }

    pub fn evaluate(&self, value: &serde_json::Value) -> Option<bool>
    {
        if let Some(bit) = self.bit
        {
            let integer = value
                .as_i64()
                .or_else(|| value.as_u64().and_then(|unsigned| i64::try_from(unsigned).ok()))?;
            let mask = 1i64.checked_shl(u32::from(bit))?;
            return Some(integer & mask != 0);
        }
        if let Some(equals) = &self.equals
        {
            return Some(equals.matches(value));
        }
        if self.at_least.is_none() && self.at_most.is_none()
        {
            return Some(truthy_value(value));
        }
        let actual = value.as_f64()?;
        let is_beyond = |limit: &Option<ConditionValue>, side: std::cmp::Ordering| -> Option<bool> {
            let Some(limit) = limit else
            {
                return Some(false);
            };
            return Some(actual.total_cmp(&limit.as_f64()?) == side);
        };
        return Some(!is_beyond(&self.at_least, std::cmp::Ordering::Less)? && !is_beyond(&self.at_most, std::cmp::Ordering::Greater)?);
    }
}

fn truthy_value(value: &serde_json::Value) -> bool
{
    return match value
    {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(flag) => *flag,
        serde_json::Value::Number(number) => number
            .as_f64()
            .is_some_and(|value| value.total_cmp(&0.0) != std::cmp::Ordering::Equal),
        serde_json::Value::String(text) => !text.is_empty(),
        serde_json::Value::Array(items) => !items.is_empty(),
        serde_json::Value::Object(map) => !map.is_empty(),
    };
}

/// Where one item's state comes from.
#[derive(Clone, Debug)]
pub enum ItemState
{
    /// Done when the field meets the condition.
    Field
    {
        path: String,
        condition: StateCondition,
    },
    /// Done when the field is greater than the sum of the other fields.
    Exceeds
    {
        path: String,
        others: Vec<String>,
    },
    /// Done when the fields together come to at least so much.
    Sum
    {
        paths: Vec<String>,
        at_least: u64,
    },
    /// Done when the stored handle no longer names a live element.
    Handle(HandleState),
    /// Decided by an array element found by a value it holds.
    Element(ElementState),
    /// Done when any element of a scalar array holds `value`.
    Contains
    {
        array: String,
        value: ElementKey,
    },
    /// Done when any of these is.
    AnyOf(Vec<ItemState>),
}

/// An item tracked by a stored handle to an array element. The low 16 bits of
/// the handle are the element's index and the high 16 bits its generation;
/// the element is gone when its slot carries another generation or meets the
/// `removed` condition.
#[derive(Clone, Debug)]
pub struct HandleState
{
    pub handle: String,
    pub into: String,
    pub generation: String,
    pub(crate) removed_field: String,
    pub removed: StateCondition,
}

/// Where a category's item states come from.
#[derive(Clone, Debug)]
pub enum StateSpec
{
    /// The save stores only how many items are done. With `in_order` the items
    /// are numbered as they are done, so the count tells which; without it they
    /// can be done in any order, and the count does not say which are left.
    Count
    {
        field: String,
        in_order: bool,
        /// The save says in which order the items are done.
        order: Option<DoneOrder>,
    },
    /// One state per item, in item order. `verify_count` names the save's own
    /// count of done items, which must agree with the states.
    PerItem
    {
        states: Vec<ItemState>,
        verify_count: Option<String>,
    },
    /// The save does not record the items: every one of them is unknown in
    /// every save, and the user keeps their own mark for each.
    ByHand,
}

/// An array with the number of the item that comes first, second and so on, drawn anew for
/// each playthrough. The first item of the category has the number `first`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DoneOrder
{
    pub array: String,
    #[serde(default)]
    pub first: i64,
}

impl DoneOrder
{
    /// Which items are done when the first `count` of the order are. None when the save does
    /// not have the order, or what is there names an item twice.
    pub(super) fn done(&self, fields: &SaveFields<'_>, count: usize, total: usize) -> Option<Vec<bool>>
    {
        let mut done: Vec<Option<bool>> = vec![None; total];
        for place in 0..total
        {
            let number = fields.value(&element_path(&self.array, place, None))?.as_i64()?;
            let state = done.get_mut(usize::try_from(number.checked_sub(self.first)?).ok()?)?;
            if state.replace(place < count).is_some()
            {
                return None;
            }
        }
        return done.into_iter().collect();
    }
}

impl StateSpec
{
    /// The values by which the record of the item at `index` is found, as text.
    pub(crate) fn record_keys(&self, index: usize) -> Vec<String>
    {
        let StateSpec::PerItem { states, .. } = self else
        {
            return Vec::new();
        };
        let Some(ItemState::Element(element)) = states.get(index) else
        {
            return Vec::new();
        };
        let keys = match &element.search
        {
            ElementSearch::One(key) | ElementSearch::Gone(key) => std::slice::from_ref(key),
            ElementSearch::Any(keys) => keys,
        };
        return keys.iter().map(ElementKey::as_plain_text).collect();
    }

    /// Whether a save can turn out to have no record of the item at `index`.
    pub(super) fn can_lack_record(&self, index: usize) -> bool
    {
        let StateSpec::PerItem { states, .. } = self else
        {
            return false;
        };
        return matches!(states.get(index), Some(ItemState::Element(element)) if element.can_lack_record());
    }
}

impl ItemState
{
    /// The arrays this state searches, each with the subfield it searches by.
    pub(super) fn searched_arrays(&self) -> Vec<ElementIndexKey<'_>>
    {
        return match self
        {
            ItemState::Element(element) => vec![element.index()],
            ItemState::Contains { array, .. } => vec![(array.as_str(), None)],
            ItemState::AnyOf(states) => states.iter().flat_map(ItemState::searched_arrays).collect(),
            ItemState::Field { .. } | ItemState::Exceeds { .. } | ItemState::Sum { .. } | ItemState::Handle(_) => Vec::new(),
        };
    }

    /// Whether the save keeps the records this state searches, but none for
    /// this item: the game that wrote the save does not have the item.
    pub(super) fn has_no_record(&self, fields: &SaveFields<'_>) -> bool
    {
        let ItemState::Element(element) = self else
        {
            return false;
        };
        return element.has_no_record(fields);
    }

    /// The item's state, or `None` when the save lacks a field it needs.
    pub(super) fn evaluate(&self, fields: &SaveFields<'_>) -> Option<bool>
    {
        return match self
        {
            ItemState::Field { path, condition } => condition.evaluate(fields.value(path)?),
            ItemState::Exceeds { path, others } =>
            {
                let value = fields.value(path)?.as_f64()?;
                let sum = sum_of(others, fields)?;
                Some(value.total_cmp(&sum) == std::cmp::Ordering::Greater)
            }
            ItemState::Sum { paths, at_least } => Some(whole(sum_of(paths, fields)?) >= *at_least),
            ItemState::Handle(handle) => handle.is_gone(fields),
            ItemState::Element(element) => element.is_done(fields),
            ItemState::Contains { array, value } =>
            {
                match fields.find_element((array.as_str(), None), value)
                {
                    ElementMatch::Unread => None,
                    ElementMatch::Absent => Some(false),
                    ElementMatch::One(_) | ElementMatch::Several => Some(true),
                }
            }
            // One that is done settles it. Else the save has to answer for all of them.
            ItemState::AnyOf(states) =>
            {
                let found: Vec<Option<bool>> = states.iter().map(|state| return state.evaluate(fields)).collect();
                if found.contains(&Some(true)) { Some(true) } else { (!found.contains(&None)).then_some(false) }
            }
        };
    }
}

/// What the fields hold together, or nothing when the save lacks one of them.
pub(super) fn sum_of(paths: &[String], fields: &SaveFields<'_>) -> Option<f64>
{
    return paths.iter().try_fold(0.0f64, |sum, path| return Some(sum + fields.value(path)?.as_f64()?));
}

impl HandleState
{
    /// The element the handle names, and whether it is still the same one.
    fn element(&self, fields: &SaveFields<'_>) -> Option<(usize, bool)>
    {
        let handle = fields.value(&self.handle)?.as_u64()?;
        let index = usize::try_from(handle & 0xffff).ok()?;
        let generation_path = element_path(&self.into, index, Some(&self.generation));
        let generation = fields.value(&generation_path)?.as_u64()?;
        return Some((index, generation == handle >> 16));
    }

    /// The path of the element while it is the one the handle was made for.
    pub(super) fn live_element(&self, fields: &SaveFields<'_>) -> Option<String>
    {
        let (index, is_same) = self.element(fields)?;
        return is_same.then(|| return element_path(&self.into, index, None));
    }

    fn is_gone(&self, fields: &SaveFields<'_>) -> Option<bool>
    {
        let (index, is_same) = self.element(fields)?;
        if !is_same
        {
            return Some(true);
        }
        let removed_path = element_path(&self.into, index, Some(&self.removed_field));
        return self.removed.evaluate(fields.value(&removed_path)?);
    }
}
