//! What a save holds and how two saves of a game differ, by the names a player
//! uses. A record in no fixed place, such as a weapon carried, is told by what it
//! is, and found in the other save by that as well.

use super::{SaveSheet, SheetCondition, other_spelling};
use crate::save_layout::annotated::AnnotatedLayout;
use std::collections::{BTreeMap, VecDeque};

/// One value of a save that has a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToldValue
{
    /// The group it stands in.
    pub group: String,
    /// What it is called, with the column where the group has several.
    pub name: String,
    /// What else a player may look for it by.
    pub also_called: Vec<String>,
    pub address: String,
    /// What the save holds.
    pub value: String,
    /// The same in words: the name of the value, or the number, no longer than it
    /// says something, with its unit.
    pub told: String,
}

/// A named value that is not the same in both saves; `None` where a save has no
/// such value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedDifference
{
    pub ours: Option<ToldValue>,
    pub theirs: Option<ToldValue>,
}

impl NamedDifference
{
    /// The value of either save, for what is the same in both: its group and name.
    pub fn either(&self) -> Option<&ToldValue>
    {
        return self.ours.as_ref().or(self.theirs.as_ref());
    }
}

impl SaveSheet
{
    /// Every named value of the save whose fields `held` gives, in the order of
    /// the page.
    #[must_use]
    pub fn told<'v>(&'v self, held: impl Fn(&str) -> Option<&'v str>) -> Vec<ToldValue>
    {
        let mut told = Vec::new();
        for group in &self.groups
        {
            let is_listed = |condition: &SheetCondition| return held(&condition.field).is_some_and(|held| return condition.holds(held));
            for value in group.values.iter().filter(|value| return value.when.iter().all(is_listed))
            {
                let title = value.title(&held);
                for (place, field) in value.fields.iter().enumerate()
                {
                    let Some((field, holds)) = field.as_ref().and_then(|field| return Some((field, held(&field.address)?))) else
                    {
                        continue;
                    };
                    let column = group.columns.get(place);
                    told.push(ToldValue {
                        group: group.name.clone(),
                        name: column.map_or_else(|| return title.to_string(), |column| return format!("{title}, {column}")),
                        also_called: value.also_called.clone(),
                        address: field.address.clone(),
                        value: holds.to_string(),
                        told: field.called(holds).unwrap_or_else(|| return format!("{} {}", short(holds), value.unit).trim_end().to_string()),
                    });
                }
            }
        }
        return told;
    }

    /// Every named value of an interpreted save. One that only the reader of its
    /// package knows is there without what the save holds.
    #[must_use]
    pub fn told_in(&self, save: &AnnotatedLayout) -> Vec<ToldValue>
    {
        let open = save.fields.iter().filter(|field| return field.closed_by.is_none());
        let held: BTreeMap<&str, String> = open.map(|field| return (field.path.as_str(), field.shown())).collect();
        let unread = (!save.lists_every_field).then_some("");
        let read = |address: &str| return held.get(address).or_else(|| return held.get(other_spelling(address).as_str()));
        let mut told = self.told(|address| return read(address).map(String::as_str).or(unread));
        for value in told.iter_mut().filter(|value| return value.value.is_empty())
        {
            value.told.clear();
        }
        return told;
    }
}

/// A number with two decimals at most. The game counts in fractions that a player
/// never sees, and what is not a number stays as it is.
fn short(value: &str) -> String
{
    // Two decimals are cents, and a sum of money keeps them.
    let has_other = value.split_once('.').is_some_and(|(_, decimals)| return decimals.len() != 2);
    return match value.parse::<f64>()
    {
        Ok(number) if has_other && number.is_finite() =>
        {
            let rounded = format!("{number:.2}");
            rounded.trim_end_matches('0').trim_end_matches('.').to_string()
        }
        _ => value.to_string(),
    };
}

/// How two saves of a game differ, group by group: the values of the first save in
/// its order, and then those that only the second has. Several of one name, such as two pistols,
/// are matched in their order. What reads the same is no difference to a player.
#[must_use]
pub fn named_differences(ours: Vec<ToldValue>, theirs: Vec<ToldValue>) -> Vec<NamedDifference>
{
    let mut groups: Vec<String> = Vec::new();
    for value in ours.iter().chain(&theirs)
    {
        if !groups.contains(&value.group)
        {
            groups.push(value.group.clone());
        }
    }
    let mut waiting: BTreeMap<(String, String), VecDeque<usize>> = BTreeMap::new();
    for (place, value) in theirs.iter().enumerate()
    {
        waiting.entry((value.group.clone(), value.name.clone())).or_default().push_back(place);
    }
    let mut theirs: Vec<Option<ToldValue>> = theirs.into_iter().map(Some).collect();
    let mut found = Vec::new();
    for value in ours
    {
        let same = waiting.get_mut(&(value.group.clone(), value.name.clone())).and_then(VecDeque::pop_front);
        let other = same.and_then(|place| return theirs.get_mut(place)).and_then(Option::take);
        if other.as_ref().is_none_or(|other| return other.told != value.told)
        {
            found.push(NamedDifference { ours: Some(value), theirs: other });
        }
    }
    found.extend(theirs.into_iter().flatten().map(|value| return NamedDifference { ours: None, theirs: Some(value) }));
    found.sort_by_key(|change| {
        return change.either().and_then(|value| return groups.iter().position(|group| return *group == value.group));
    });
    return found;
}
