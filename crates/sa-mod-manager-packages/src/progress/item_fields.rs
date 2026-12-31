//! Which record of a save holds which checklist item, so that a record can be
//! shown by the name the game's player knows.

use crate::save_layout::annotated::AnnotatedLayout;
use crate::prelude::*;
use super::element_state::ElementSearch;
use super::save_fields::{ElementMatch, SaveFields, element_path};
use super::schema::{ProgressCategory, ProgressLayout};
use super::state::{ElementKey, ItemState, StateSpec};

/// How many items without a common name are written out.
const NAMED_ITEMS: usize = 3;

/// One checklist item that a field holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldItem
{
    pub category_id: String,
    pub category: String,
    pub id: String,
    pub name: String,
}

/// A category of the checklist with the names of all that it lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedCategory
{
    pub id: String,
    pub name: String,
    pub items: Vec<String>,
}

/// The checklist items of one save by the field or the record that holds them.
#[derive(Clone, Debug, Default)]
pub struct ItemFields
{
    by_place: BTreeMap<String, Vec<FieldItem>>,
    /// The whole checklist, also what the save has no record of.
    listed: Vec<ListedCategory>,
}

impl ItemFields
{
    pub fn read(progress: &ProgressLayout, annotated: &AnnotatedLayout) -> ItemFields
    {
        let own = || return progress.categories.iter().filter(|category| return category.companion.is_none());
        let searched = own()
            .filter_map(|category| match &category.state
            {
                StateSpec::PerItem { states, .. } => Some(states),
                StateSpec::Count { .. } | StateSpec::ByHand => None,
            })
            .flatten()
            .flat_map(ItemState::searched_arrays)
            .collect();
        let fields = SaveFields::new(annotated, &searched);
        let names = |category: &ProgressCategory| return category.items.iter().map(|item| return item.name.clone()).collect();
        let listed = progress.categories.iter().map(|category| return ListedCategory { id: category.id.clone(), name: category.name.clone(), items: names(category) });
        let mut found = ItemFields { listed: listed.collect(), ..ItemFields::default() };
        for category in own()
        {
            let StateSpec::PerItem { states, .. } = &category.state else
            {
                continue;
            };
            for (item, state) in category.items.iter().zip(states)
            {
                for place in state.places(&fields)
                {
                    found.by_place.entry(place).or_default().push(FieldItem {
                        category_id: category.id.clone(),
                        category: category.name.clone(),
                        id: item.id.clone(),
                        name: item.name.clone(),
                    });
                }
            }
        }
        return found;
    }

    /// Every name in a save that says what is done: the fields and the records of the items,
    /// the totals beside them, and the lists that are searched for an item. In those a new one
    /// stands where none was before.
    #[must_use]
    pub fn names(&self, progress: &ProgressLayout) -> BTreeSet<String>
    {
        let mut names: BTreeSet<String> = self.by_place.keys().cloned().collect();
        for category in progress.categories.iter().filter(|category| return category.companion.is_none())
        {
            match &category.state
            {
                StateSpec::Count { field, .. } => names.extend([field.clone()]),
                StateSpec::ByHand =>
                {}
                StateSpec::PerItem { states, verify_count } =>
                {
                    names.extend(verify_count.clone());
                    names.extend(states.iter().flat_map(ItemState::searched_arrays).map(|(list, _)| return list.to_string()));
                }
            }
        }
        return names;
    }

    /// The checklist that these are of, for somebody who needs no more than its names.
    #[must_use]
    pub fn into_checklist(self) -> Vec<ListedCategory>
    {
        return self.listed;
    }

    /// The lists of the save in which items of these categories stand by their number,
    /// as `script.global` for `script.global[448]`.
    pub(super) fn lists_of(&self, is_wanted: impl Fn(&str) -> bool) -> BTreeSet<&str>
    {
        let wanted = self.by_place.iter().filter(|(_, items)| return items.iter().any(|item| return is_wanted(&item.category_id)));
        return wanted.filter_map(|(place, _)| return list_of(place)).collect();
    }

    /// Where the save holds each item of a category, by the item's id.
    pub fn places_in(&self, category: &str) -> BTreeMap<String, String>
    {
        let items = self.by_place.iter().flat_map(|(place, items)| return items.iter().map(move |item| return (place, item)));
        return items
            .filter(|(_, item)| return item.category_id == category)
            .map(|(place, item)| return (item.id.clone(), place.clone()))
            .collect();
    }

    /// The items that the field at `path` holds, or that the record it is part
    /// of holds.
    pub fn at(&self, path: &str) -> &[FieldItem]
    {
        return self
            .by_place
            .get(path)
            .or_else(|| return self.by_place.get(record_of(path)?))
            .map_or(&[], Vec::as_slice);
    }
}

/// The list a number stands in: `races` for `races[3]`.
pub(super) fn list_of(path: &str) -> Option<&str>
{
    return path.strip_suffix(']')?.rsplit_once('[').map(|(list, _)| return list);
}

/// The array element a field is part of: `races[3]` for `races[3].medal`.
pub fn record_of(path: &str) -> Option<&str>
{
    let end = path.rfind(']')?;
    return path.get(..=end);
}

/// What a field that holds these items is called: `Races: Downtown 1`.
pub fn items_label(items: &[FieldItem]) -> Option<String>
{
    let first = items.first()?;
    let names: Vec<&str> = items.iter().map(|item| return item.name.as_str()).collect();
    let name = common_name(&names).map_or_else(
        || {
            let listed = names.get(..NAMED_ITEMS).unwrap_or(&names).join(", ");
            return match names.len().saturating_sub(NAMED_ITEMS)
            {
                0 => listed,
                others => format!("{listed} and {others} more"),
            };
        },
        str::to_string,
    );
    return Some(format!("{}: {name}", first.category));
}

/// What the names of several items start with, up to a comma or a colon:
/// `Suburbs Chop Shop` for `Suburbs Chop Shop: Compton` and the other cars it
/// wants. `None` when they have no such start.
pub fn common_name<'a>(names: &[&'a str]) -> Option<&'a str>
{
    let (first, others) = names.split_first()?;
    let mut common = *first;
    for name in others
    {
        let same = common.char_indices().zip(name.chars()).find(|((_, left), right)| return left != right);
        let length = same.map_or(common.len().min(name.len()), |((index, _), _)| return index);
        common = common.get(..length)?;
    }
    if names.contains(&common)
    {
        return Some(common);
    }
    let end = common.rfind([',', ':'])?;
    return common.get(..end).filter(|name| return !name.is_empty());
}

impl ItemState
{
    /// The fields and array elements of this save that hold the item.
    fn places(&self, fields: &SaveFields<'_>) -> Vec<String>
    {
        let one = |array: &str, found: ElementMatch| match found
        {
            ElementMatch::One(element) => vec![element_path(array, element, None)],
            ElementMatch::Absent | ElementMatch::Several | ElementMatch::Unread => Vec::new(),
        };
        return match self
        {
            ItemState::Field { path, .. } | ItemState::Exceeds { path, .. } =>
            {
                // The rest of the record goes by the item's name too.
                let record = record_of(path).filter(|record| return *record != path.as_str());
                std::iter::once(path.clone()).chain(record.map(str::to_string)).collect()
            }
            ItemState::Sum { paths, .. } => paths.clone(),
            ItemState::AnyOf(states) => states.iter().flat_map(|state| return state.places(fields)).collect(),
            ItemState::Handle(handle) =>
            {
                std::iter::once(handle.handle.clone()).chain(handle.live_element(fields)).collect()
            }
            ItemState::Contains { array, value } => one(array, fields.find_element((array.as_str(), None), value)),
            ItemState::Element(element) =>
            {
                let holding = |key: &ElementKey| {
                    return fields.elements_holding(element.index(), key).unwrap_or(&[]).to_vec();
                };
                let elements = match &element.search
                {
                    ElementSearch::One(key) | ElementSearch::Gone(key) =>
                    {
                        return one(&element.array, fields.find_element(element.index(), key));
                    }
                    ElementSearch::Any(keys) => keys.iter().flat_map(holding).collect::<Vec<_>>(),
                };
                elements.into_iter().map(|index| return element_path(&element.array, index, None)).collect()
            }
        };
    }
}
