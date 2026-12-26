//! Item states of the progress engine (G8): where an item's done state is read
//! from, one expression per item, and how it is evaluated against a save.

use crate::prelude::*;
use super::save_fields::{ElementIndexKey, ElementMatch, SaveFields, element_path};

/// A literal condition value declared in package data.
#[derive(Clone, Debug)]
pub(crate) enum ConditionValue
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
    pub(crate) fn matches(&self, value: &serde_json::Value) -> bool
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

    pub(crate) fn as_f64(&self) -> Option<f64>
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
pub(crate) struct ElementKey(String);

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

    pub(super) fn as_json_text(&self) -> &str
    {
        return &self.0;
    }
}

/// The declared condition a field value must meet.
#[derive(Clone, Debug, Default)]
pub(crate) struct StateCondition
{
    pub(crate) equals: Option<ConditionValue>,
    pub(crate) at_least: Option<ConditionValue>,
    pub(crate) bit: Option<u8>,
}

impl StateCondition
{
    pub(crate) fn evaluate(&self, value: &serde_json::Value) -> Option<bool>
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
        if let Some(at_least) = &self.at_least
        {
            let threshold = at_least.as_f64()?;
            let actual = value.as_f64()?;
            return Some(actual.total_cmp(&threshold) != std::cmp::Ordering::Less);
        }
        return Some(truthy_value(value));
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
pub(crate) enum ItemState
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
    /// Done when the stored handle no longer names a live element.
    Handle(HandleState),
    /// Decided by the one element that holds `key`.
    Element(ElementState),
    /// Done when any element of a scalar array holds `value`.
    Contains
    {
        array: String,
        value: ElementKey,
    },
}

/// An item tracked by an array element found by a value it holds, for a save
/// that keeps records in no fixed order. The item is done when the one element
/// meets the condition; no such element, or several, leaves it unknown.
///
/// With `gone` the element is the item for as long as it is still to be had:
/// the item is done when no element holds the value and meets the condition.
#[derive(Clone, Debug)]
pub(crate) struct ElementState
{
    pub(crate) array: String,
    pub(crate) key_field: String,
    pub(crate) key: ElementKey,
    pub(crate) field: String,
    pub(crate) condition: StateCondition,
    pub(crate) gone: bool,
}

/// An item tracked by a stored handle to an array element. The low 16 bits of
/// the handle are the element's index and the high 16 bits its generation;
/// the element is gone when its slot carries another generation or meets the
/// `removed` condition.
#[derive(Clone, Debug)]
pub(crate) struct HandleState
{
    pub(crate) handle: String,
    pub(crate) into: String,
    pub(crate) generation: String,
    pub(crate) removed_field: String,
    pub(crate) removed: StateCondition,
}

/// Where a category's item states come from.
#[derive(Clone, Debug)]
pub(crate) enum StateSpec
{
    /// The save stores only how many items are done.
    Count
    {
        field: String,
    },
    /// One state per item, in item order. `verify_count` names the save's own
    /// count of done items, which must agree with the states.
    PerItem
    {
        states: Vec<ItemState>,
        verify_count: Option<String>,
    },
}

impl StateSpec
{
    /// Whether a save can turn out to have no record of the item at `index`.
    pub(super) fn can_lack_record(&self, index: usize) -> bool
    {
        let StateSpec::PerItem { states, .. } = self else
        {
            return false;
        };
        return matches!(states.get(index), Some(ItemState::Element(element)) if !element.gone);
    }
}

impl ItemState
{
    /// The array this state searches, and the subfield it searches by.
    pub(super) fn searched_array(&self) -> Option<ElementIndexKey<'_>>
    {
        return match self
        {
            ItemState::Element(element) => Some(element.index()),
            ItemState::Contains { array, .. } => Some((array.as_str(), None)),
            ItemState::Field { .. } | ItemState::Exceeds { .. } | ItemState::Handle(_) => None,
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
        return !element.gone
            && fields.find_element(element.index(), &element.key) == ElementMatch::Absent;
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
                let mut sum = 0.0f64;
                for other in others
                {
                    sum += fields.value(other)?.as_f64()?;
                }
                Some(value.total_cmp(&sum) == std::cmp::Ordering::Greater)
            }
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
        };
    }
}

impl ElementState
{
    fn index(&self) -> ElementIndexKey<'_>
    {
        return (self.array.as_str(), Some(self.key_field.as_str()));
    }

    fn is_done(&self, fields: &SaveFields<'_>) -> Option<bool>
    {
        let matched = match fields.find_element(self.index(), &self.key)
        {
            ElementMatch::One(element) =>
            {
                let path = element_path(&self.array, element, Some(&self.field));
                self.condition.evaluate(fields.value(&path)?)?
            }
            ElementMatch::Absent if self.gone => false,
            ElementMatch::Absent | ElementMatch::Several | ElementMatch::Unread => return None,
        };
        return Some(matched != self.gone);
    }
}

impl HandleState
{
    fn is_gone(&self, fields: &SaveFields<'_>) -> Option<bool>
    {
        let handle = fields.value(&self.handle)?.as_u64()?;
        let index = usize::try_from(handle & 0xffff).ok()?;
        let generation_path = element_path(&self.into, index, Some(&self.generation));
        let generation = fields.value(&generation_path)?.as_u64()?;
        if generation != handle >> 16
        {
            return Some(true);
        }
        let removed_path = element_path(&self.into, index, Some(&self.removed_field));
        return self.removed.evaluate(fields.value(&removed_path)?);
    }
}
