//! `save-editor.toml`: what a player looks for in a save, by the names a player
//! uses. A layout says where every field is; this says which few of them matter,
//! puts them in groups, and names the values that are only numbers in the file.

mod condition;
mod figures;
mod named_differences;
mod schema;
#[cfg(test)]
mod tests;

use crate::package_store::platform_packages;
use crate::prelude::*;
use crate::search_words::SearchWords;
use std::sync::Arc;

pub use self::condition::SheetCondition;
pub use self::figures::figure;
pub use self::named_differences::{NamedDifference, ToldValue, named_differences};
pub(crate) use self::schema::parse_save_sheet;

const SHEET_FILE: &str = "save-editor.toml";

/// The named values of one game's saves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveSheet
{
    pub groups: Vec<SheetGroup>,
}

/// Values that belong together, such as those of one character.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetGroup
{
    pub name: String,
    pub note: String,
    /// What the fields of a value stand for, when it has several beside each other.
    pub columns: Vec<String>,
    pub values: Vec<SheetValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SheetValue
{
    pub name: String,
    /// What else a player may look for it by.
    pub also_called: Vec<String>,
    /// What the save itself calls the record, when its place tells nothing.
    pub called_by: Option<RecordName>,
    /// All of these have to hold in a save for the value to be listed.
    pub when: Vec<SheetCondition>,
    pub note: String,
    pub unit: String,
    /// One for each column of the group; nothing where a column has no such value.
    pub fields: Vec<Option<SheetField>>,
}

/// The field that tells which thing a record is about.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordName
{
    pub address: String,
    pub names: Arc<ValueNames>,
}

/// What a number says that stands for nothing to count.
const NONE: &str = "None";

#[derive(Clone, Debug, PartialEq)]
pub struct SheetField
{
    pub address: String,
    /// Fields that the game keeps the same as this one.
    pub also: Vec<String>,
    /// From the least to the most that makes sense in the game.
    pub limits: Option<[f64; 2]>,
    /// The number outside of them that says there is nothing to count.
    pub none: Option<String>,
    /// The save has a share of one, which reads better as a percentage.
    pub is_percent: bool,
    pub names: Option<Arc<ValueNames>>,
    /// Yes or no, whatever the save writes for them.
    pub is_switch: bool,
}

impl SheetField
{
    /// What a value of this field is called; nothing for a plain number.
    #[must_use]
    pub fn called(&self, value: &str) -> Option<String>
    {
        // What a save has as true or false needs no list to be read as yes or no.
        if self.is_switch || (self.names.is_none() && matches!(value, "true" | "false"))
        {
            return Some(if is_on(value) { "Yes" } else { "No" }.to_string());
        }
        if self.none.as_deref() == Some(value)
        {
            return Some(NONE.to_string());
        }
        if self.is_percent
        {
            let percent = value.parse::<f64>().ok()? * 100.0;
            return Some(format!("{}%", self::figures::short(&format!("{percent:.4}"))));
        }
        return self.names.as_ref()?.name_of(value).map(str::to_string);
    }
}

/// The share of one that a typed percentage stands for, with its sign or without.
#[must_use]
pub fn share_of(percent: &str) -> Option<f64>
{
    let number = percent.trim().trim_end_matches('%').trim_end();
    return number.parse::<f64>().ok().map(|percent| return percent / 100.0);
}

/// The other way to write a place in a list: `stats.int.5` for `stats.int[5]`, and the
/// other way round. The reader of a package and its layout can differ in that.
fn other_spelling(address: &str) -> String
{
    if address.contains('[')
    {
        return address.replace('[', ".").replace(']', "");
    }
    let is_place = |part: &str| return !part.is_empty() && part.bytes().all(|byte| return byte.is_ascii_digit());
    let mut other = String::new();
    for part in address.split('.')
    {
        match (other.is_empty(), is_place(part))
        {
            (true, _) => other.push_str(part),
            (false, true) => other.push_str(&format!("[{part}]")),
            (false, false) => other.push_str(&format!(".{part}")),
        }
    }
    return other;
}

/// Whether a field that is yes or no says yes.
#[must_use]
pub fn is_on(value: &str) -> bool
{
    return matches!(value, "true" | "1");
}

/// What each value of a field is called, in the order it is offered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValueNames
{
    named: Vec<(String, String)>,
}

impl ValueNames
{
    #[must_use]
    pub fn name_of(&self, value: &str) -> Option<&str>
    {
        return self.iter().find(|(named, _)| return *named == value).map(|(_, name)| return name);
    }

    /// Every value with its name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)>
    {
        return self.named.iter().map(|(value, name)| return (value.as_str(), name.as_str()));
    }
}

impl SheetValue
{
    /// What a player calls it, in a save that holds these values.
    pub fn title<'v>(&'v self, held: impl Fn(&str) -> Option<&'v str>) -> &'v str
    {
        let called = self.called_by.as_ref().and_then(|record| return record.names.name_of(held(&record.address)?));
        return called.unwrap_or(&self.name);
    }

    /// What one of its fields holds, as a player reads it: a name, or a figure with what
    /// it counts.
    #[must_use]
    pub fn in_words(&self, field: &SheetField, holds: &str) -> String
    {
        return field.called(holds).unwrap_or_else(|| return self::figures::with_unit(holds, &self.unit));
    }

    /// The fields it has, without the empty places.
    pub fn present(&self) -> impl Iterator<Item = &SheetField>
    {
        return self.fields.iter().flatten();
    }
}

impl SaveSheet
{
    /// What of it a save has, by what it holds at each address. A field that is not in
    /// the save leaves an empty place; a value without any field, or whose `when` does
    /// not hold, goes, and so does a group without values. A record is named by what it
    /// holds.
    #[must_use]
    pub fn of_save(mut self, held: impl Fn(&str) -> Option<String>) -> Self
    {
        let spelled = |address: String| {
            return if held(&address).is_some() { Some(address) } else { Some(other_spelling(&address)).filter(|other| return held(other).is_some()) };
        };
        let holds = |condition: &SheetCondition| {
            return spelled(condition.field.clone()).and_then(|field| return held(&field)).is_some_and(|held| return condition.holds(&held));
        };
        for group in &mut self.groups
        {
            for value in &mut group.values
            {
                for field in &mut value.fields
                {
                    *field = field.take().and_then(|field| {
                        let address = spelled(field.address)?;
                        return Some(SheetField { address, also: field.also.into_iter().filter_map(&spelled).collect(), ..field });
                    });
                }
                if let Some(record) = &mut value.called_by
                {
                    record.address = spelled(record.address.clone()).unwrap_or_else(|| return record.address.clone());
                    if let Some(name) = held(&record.address).and_then(|holds| return Some(record.names.name_of(&holds)?.to_string()))
                    {
                        value.name = name;
                    }
                }
            }
            group.values.retain(|value| return value.present().next().is_some() && value.when.iter().all(holds));
        }
        self.groups.retain(|group| return !group.values.is_empty());
        return self;
    }

    /// The values with every one of `words` in a name of theirs or of their group.
    #[must_use]
    pub fn matching<'v>(&'v self, words: &str, held: impl Fn(&str) -> Option<&'v str>) -> Self
    {
        let words = SearchWords::new(words);
        let is_it = |group: &str, value: &'v SheetValue| {
            let told: Vec<&str> = [value.title(&held), group].into_iter().chain(value.also_called.iter().map(String::as_str)).collect();
            return words.left_by(&told).is_empty();
        };
        let mut found = self.clone();
        for (group, whole) in found.groups.iter_mut().zip(&self.groups)
        {
            if !words.are_in(&whole.name)
            {
                group.values = whole.values.iter().filter(|value| return is_it(&whole.name, value)).cloned().collect();
            }
        }
        found.groups.retain(|group| return !group.values.is_empty());
        return found;
    }

    /// The value that this field is a part of.
    #[must_use]
    pub fn value_at(&self, address: &str) -> Option<&SheetValue>
    {
        let other = other_spelling(address);
        let mut values = self.groups.iter().flat_map(|group| return &group.values);
        return values.find(|value| return value.present().any(|field| return field.address == address || field.address == other));
    }

    /// From the least to the most that makes sense in the game for a field.
    #[must_use]
    pub fn limits_of(&self, address: &str) -> Option<[f64; 2]>
    {
        let other = other_spelling(address);
        let mut fields = self.groups.iter().flat_map(|group| return &group.values).flat_map(SheetValue::present);
        return fields.find(|field| return field.address == address || field.address == other)?.limits;
    }

    /// Whether that value of a field says that there is nothing to count, as the rounds
    /// for which nobody has a weapon.
    #[must_use]
    pub fn is_none_at(&self, address: &str, value: &str) -> bool
    {
        let other = other_spelling(address);
        let mut fields = self.groups.iter().flat_map(|group| return &group.values).flat_map(SheetValue::present);
        return fields.any(|field| return (field.address == address || field.address == other) && field.none.as_deref() == Some(value));
    }

    /// The fields the game keeps the same as the one that `is_it` finds.
    pub fn along<'s>(&'s self, is_it: impl Fn(&str) -> bool + 's) -> impl Iterator<Item = &'s str> + 's
    {
        let fields = self.groups.iter().flat_map(|group| return &group.values).flat_map(SheetValue::present);
        return fields.filter(move |field| return !field.also.is_empty() && is_it(&field.address)).flat_map(|field| return field.also.iter().map(String::as_str));
    }

    /// What a field is called in a sentence: its value, and its column behind
    /// it. A field that goes along with another one is called as that is.
    #[must_use]
    pub fn called(&self, address: &str) -> Option<String>
    {
        let other = other_spelling(address);
        let is_it = |own: &str| return own == address || own == other;
        for group in &self.groups
        {
            for value in &group.values
            {
                let place = value.fields.iter().position(|field| {
                    return field.as_ref().is_some_and(|field| return is_it(&field.address) || field.also.iter().any(|also| return is_it(also)));
                });
                if let Some(place) = place
                {
                    let column = group.columns.get(place).map(|column| return format!(" ({column})")).unwrap_or_default();
                    return Some(format!("{}{column}", value.name));
                }
            }
        }
        return None;
    }

    /// Each field with its group, its value and its column in words.
    pub fn field_names(&self) -> impl Iterator<Item = (&str, String)>
    {
        return self.groups.iter().flat_map(|group| {
            return group.values.iter().flat_map(move |value| {
                return value.fields.iter().enumerate().filter_map(move |(place, field)| {
                    let column = group.columns.get(place).map(|column| return format!(", {column}")).unwrap_or_default();
                    return Some((field.as_ref()?.address.as_str(), format!("{}: {}{column}", group.name, value.name)));
                });
            });
        });
    }
}

/// The named values of the package `id`; nothing when it names none.
pub fn sheet_of_package(id: &str) -> Result<Option<SaveSheet>, AppError>
{
    let packages = platform_packages()
        .ok_or_else(|| return AppError::Usage("the package folders cannot be read".to_string()))?;
    let Some(record) = packages.records().iter().find(|record| return record.id == id) else
    {
        return Ok(None);
    };
    let path = record.directory.join(SHEET_FILE);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|err| return AppError::Usage(format!("read {}: {err}", path.display())))?;
    return parse_save_sheet(&text).map(Some).map_err(|err| return record.file_problem(&err));
}
