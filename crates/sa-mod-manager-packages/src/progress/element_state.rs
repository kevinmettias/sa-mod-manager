//! An item tracked by an array element that is found by a value it holds, for a
//! save that keeps its records in no fixed order.

use super::save_fields::{ElementIndexKey, ElementMatch, SaveFields, element_path};
use super::state::{ElementKey, StateCondition};

/// Which element decides the item, and what no such element means.
#[derive(Clone, Debug)]
pub enum ElementSearch
{
    /// Done when the one element that holds the value meets the condition. No
    /// such element, or several, leaves the item unknown.
    One(ElementKey),
    /// The element is the item for as long as it is still to be had: done when
    /// no element holds the value and meets the condition.
    Gone(ElementKey),
    /// Done when any element that holds one of the values meets the condition,
    /// and missing when none does. For a choice between two records, and for a
    /// list that is filled in as the game goes on.
    Any(Vec<ElementKey>),
}

#[derive(Clone, Debug)]
pub struct ElementState
{
    /// The array whose element holds the item's state.
    pub array: String,
    /// The state inside the element; `None` when the element itself is it.
    pub field: Option<String>,
    /// A second array that holds the values to search, place for place, when
    /// the elements of `array` do not hold them.
    pub(crate) key_array: Option<String>,
    pub(crate) key_field: Option<String>,
    pub search: ElementSearch,
    pub condition: StateCondition,
}

impl ElementState
{
    pub(super) fn index(&self) -> ElementIndexKey<'_>
    {
        let array = self.key_array.as_ref().unwrap_or(&self.array);
        return (array.as_str(), self.key_field.as_deref());
    }

    /// Whether a save can turn out to have no record of the item.
    pub(super) fn can_lack_record(&self) -> bool
    {
        return matches!(self.search, ElementSearch::One(_));
    }

    /// Whether the save keeps the records, but none for this item.
    pub(super) fn has_no_record(&self, fields: &SaveFields<'_>) -> bool
    {
        let ElementSearch::One(key) = &self.search else
        {
            return false;
        };
        return fields.find_element(self.index(), key) == ElementMatch::Absent;
    }

    pub(super) fn is_done(&self, fields: &SaveFields<'_>) -> Option<bool>
    {
        return match &self.search
        {
            ElementSearch::One(key) => match fields.find_element(self.index(), key)
            {
                ElementMatch::One(element) => self.meets_condition(fields, element),
                ElementMatch::Absent | ElementMatch::Several | ElementMatch::Unread => None,
            },
            ElementSearch::Gone(key) => match fields.find_element(self.index(), key)
            {
                ElementMatch::One(element) =>
                {
                    let is_there = self.meets_condition(fields, element)?;
                    Some(!is_there)
                }
                ElementMatch::Absent => Some(true),
                ElementMatch::Several | ElementMatch::Unread => None,
            },
            ElementSearch::Any(keys) => self.is_any_done(fields, keys),
        };
    }

    /// The number that decides the item: of several records it may be, the highest.
    pub(super) fn number(&self, fields: &SaveFields<'_>) -> Option<f64>
    {
        let number = |element: usize| return fields.value(&element_path(&self.array, element, self.field.as_deref()))?.as_f64();
        return match &self.search
        {
            ElementSearch::One(key) => match fields.find_element(self.index(), key)
            {
                ElementMatch::One(element) => number(element),
                ElementMatch::Absent | ElementMatch::Several | ElementMatch::Unread => None,
            },
            ElementSearch::Any(keys) => keys
                .iter()
                .filter_map(|key| return fields.elements_holding(self.index(), key))
                .flatten()
                .filter_map(|element| return number(*element))
                .reduce(f64::max),
            ElementSearch::Gone(_) => None,
        };
    }

    fn is_any_done(&self, fields: &SaveFields<'_>, keys: &[ElementKey]) -> Option<bool>
    {
        let mut is_known = true;
        for key in keys
        {
            for element in fields.elements_holding(self.index(), key)?
            {
                match self.meets_condition(fields, *element)
                {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => is_known = false,
                }
            }
        }
        return is_known.then_some(false);
    }

    fn meets_condition(&self, fields: &SaveFields<'_>, element: usize) -> Option<bool>
    {
        let path = element_path(&self.array, element, self.field.as_deref());
        return self.condition.evaluate(fields.value(&path)?);
    }
}
