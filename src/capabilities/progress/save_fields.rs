//! The annotated save as the progress engine reads it: values by path, and
//! array elements by a value they hold.

use crate::capabilities::save_layout::annotated::{AnnotatedArray, AnnotatedLayout};
use crate::prelude::*;
use super::state::ElementKey;

/// What a search for one array element found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ElementMatch
{
    /// The save has no such array, or its elements lack the key field.
    Unread,
    /// The array was read and no element holds the value.
    Absent,
    /// Exactly one element holds the value.
    One(usize),
    /// Several elements hold the value.
    Several,
}

/// Which array is searched, by which subfield (`None`: the element itself).
pub(super) type ElementIndexKey<'a> = (&'a str, Option<&'a str>);

/// The elements that hold each value, in order.
type ElementIndex = BTreeMap<String, Vec<usize>>;

pub(super) struct SaveFields<'a>
{
    values: BTreeMap<&'a str, &'a serde_json::Value>,
    /// Values that are to be written, in place of the save's own.
    written: BTreeMap<String, serde_json::Value>,
    indexes: BTreeMap<ElementIndexKey<'a>, ElementIndex>,
}

impl<'a> SaveFields<'a>
{
    /// Index the save's fields, and the elements of every array in `searched`.
    pub(super) fn new(
        annotated: &'a AnnotatedLayout,
        searched: &BTreeSet<ElementIndexKey<'a>>,
    ) -> SaveFields<'a>
    {
        let mut values = BTreeMap::new();
        for field in &annotated.fields
        {
            values.entry(field.path.as_str()).or_insert(&field.value);
        }
        let mut fields = SaveFields {
            values,
            written: BTreeMap::new(),
            indexes: BTreeMap::new(),
        };
        for key in searched
        {
            let index = annotated
                .arrays
                .iter()
                .find(|array| return array.path == key.0)
                .and_then(|array| return fields.index_elements(array, key.1));
            if let Some(index) = index
            {
                fields.indexes.insert(*key, index);
            }
        }
        return fields;
    }

    /// The value the save holds at `path`, or the one written there since.
    pub(super) fn value(&self, path: &str) -> Option<&serde_json::Value>
    {
        return self.written.get(path).or_else(|| return self.values.get(path).copied());
    }

    /// Give a field another value. Searches still find an element by the value
    /// that the save holds.
    pub(super) fn write(&mut self, path: &str, value: serde_json::Value)
    {
        self.written.insert(path.to_string(), value);
    }

    /// Go back to the values of the save, and return the written ones.
    pub(super) fn take_writes(&mut self) -> BTreeMap<String, serde_json::Value>
    {
        return std::mem::take(&mut self.written);
    }

    pub(super) fn put_writes(&mut self, written: BTreeMap<String, serde_json::Value>)
    {
        self.written = written;
    }

    /// The element of an indexed array that holds `key`.
    pub(super) fn find_element(&self, index: ElementIndexKey<'_>, key: &ElementKey) -> ElementMatch
    {
        return match self.elements_holding(index, key)
        {
            None => ElementMatch::Unread,
            Some([]) => ElementMatch::Absent,
            Some([element]) => ElementMatch::One(*element),
            Some(_) => ElementMatch::Several,
        };
    }

    /// Every element of an indexed array that holds `key`, or `None` when the
    /// save has no such array.
    pub(super) fn elements_holding<'f>(
        &'f self,
        index: ElementIndexKey<'f>,
        key: &ElementKey,
    ) -> Option<&'f [usize]>
    {
        let elements = self.indexes.get(&index)?;
        return Some(elements.get(key.as_json_text()).map_or(&[], Vec::as_slice));
    }

    fn index_elements(&self, array: &AnnotatedArray, key_field: Option<&str>) -> Option<ElementIndex>
    {
        let mut index = ElementIndex::new();
        for element in 0..array.count
        {
            let path = element_path(&array.path, element, key_field);
            let value = self.value(&path)?;
            index.entry(value.to_string()).or_default().push(element);
        }
        return Some(index);
    }
}

/// The field path of one array element, or of one of its subfields.
pub(super) fn element_path(array: &str, element: usize, subfield: Option<&str>) -> String
{
    return match subfield
    {
        Some(subfield) => format!("{array}[{element}].{subfield}"),
        None => format!("{array}[{element}]"),
    };
}
