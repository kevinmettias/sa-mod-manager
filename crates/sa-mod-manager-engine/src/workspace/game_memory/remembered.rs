//! Values that are remembered together under a name, and put back together: a place to come back to, or how much
//! health and money there was before something was tried.

use super::GameMemory;
use super::kept::OwnTable;
use crate::prelude::{AppError, BTreeMap, Deserialize, Serialize};
use sa_mod_manager_live_memory::system::pause::StandStill;
use sa_mod_manager_live_memory::table::{Entry, Table};

/// Before the id of remembered values where the id of an entry could stand as well.
const PREFIX: &str = "remembered:";

/// The value of one entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedValue
{
    /// The id of the entry.
    pub entry: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered
{
    pub name: String,
    pub values: Vec<RememberedValue>,
}

/// What stands for remembered values where keys are given to entries.
#[must_use]
pub fn key_id(id: &str) -> String
{
    return format!("{PREFIX}{id}");
}

/// The id of the remembered values that a key is for, when it is for some.
#[must_use]
pub fn of_key_id(key_id: &str) -> Option<&str>
{
    return key_id.strip_prefix(PREFIX);
}

/// The entries with a value that `words` mean: each is the id of one, or a group with everything below it.
pub fn meant_entries(table: &Table, words: &[String]) -> Result<Vec<Entry>, AppError>
{
    let mut meant: Vec<Entry> = Vec::new();
    for word in words
    {
        let below = format!("{}/", word.to_lowercase());
        let is_meant = |entry: &&Entry| {
            let group = entry.group.to_lowercase();
            return entry.id == *word || group == word.to_lowercase() || group.starts_with(&below);
        };
        let found: Vec<&Entry> = table.entries.iter().filter(is_meant).collect();
        let with_value: Vec<&Entry> = found.iter().filter(|entry| return entry.script.is_none() && entry.at.is_some()).copied().collect();
        if with_value.is_empty()
        {
            let why = if found.is_empty() { "is no entry and no group of the table" } else { "has no value that could be remembered" };
            return Err(AppError::Usage(format!("`{word}` {why}; `memory table` lists them")));
        }
        for entry in with_value
        {
            if !meant.iter().any(|known| return known.id == entry.id)
            {
                meant.push(entry.clone());
            }
        }
    }
    return Ok(meant);
}

impl OwnTable
{
    /// Keep values under a name, in place of the ones that have this name already. Returns their id.
    pub fn remember(&mut self, name: &str, values: Vec<RememberedValue>) -> Result<String, AppError>
    {
        let words = name.to_lowercase();
        let words: Vec<&str> = words.split(|letter: char| return !letter.is_alphanumeric()).filter(|word| return !word.is_empty()).collect();
        if words.is_empty()
        {
            return Err(AppError::Usage("what is remembered needs a name with letters or digits".to_string()));
        }
        let id = words.join("-");
        self.remembered.insert(id.clone(), Remembered { name: name.trim().to_string(), values });
        return Ok(id);
    }

    /// The remembered values with this id or this name.
    pub fn remembered_as(&self, name: &str) -> Result<(&String, &Remembered), AppError>
    {
        let found = self.remembered.iter().find(|(id, kept)| return **id == name || kept.name.eq_ignore_ascii_case(name.trim()));
        return found.ok_or_else(|| return AppError::Usage(format!("nothing is remembered as `{name}`; `memory remembered` lists what is")));
    }

    /// Forget values, and take their key away.
    pub fn forget_remembered(&mut self, name: &str) -> Result<Remembered, AppError>
    {
        let id = self.remembered_as(name)?.0.clone();
        self.keys.remove(&key_id(&id));
        return Ok(self.remembered.remove(&id).unwrap_or_default());
    }
}

impl GameMemory
{
    /// The values that these entries have now, all of the same moment.
    pub fn values_now(&self, entries: &[Entry]) -> Result<Vec<RememberedValue>, AppError>
    {
        let names = self.names();
        let still = StandStill::of(&self.program).map_err(AppError::Usage)?;
        let values = entries.iter().map(|entry| {
            let value = entry.read(&self.program, &names).text;
            let value = value.ok_or_else(|| return AppError::Usage(format!("`{}` cannot be read now, so nothing was remembered", entry.id)))?;
            return Ok(RememberedValue { entry: entry.id.clone(), value });
        }).collect();
        drop(still);
        return values;
    }

    /// Put remembered values back, all at once: a place that is put back number by number would be somewhere else
    /// in between. When one of them is nowhere at the moment, none is written.
    /// It is one change, which can be taken back.
    pub fn put_back(&self, remembered: &Remembered) -> Result<usize, AppError>
    {
        let names = self.names();
        let table = self.table();
        let known: BTreeMap<&str, &Entry> = table.entries.iter().map(|entry| return (entry.id.as_str(), entry)).collect();
        let mut values: Vec<(&Entry, &str)> = Vec::new();
        let still = StandStill::of(&self.program).map_err(AppError::Usage)?;
        for RememberedValue { entry, value } in &remembered.values
        {
            let entry = known.get(entry.as_str()).ok_or_else(|| return AppError::Usage(format!("the table has no entry `{entry}` any more, so nothing was put back")))?;
            if entry.read(&self.program, &names).text.is_none()
            {
                return Err(AppError::Usage(format!("`{}` is nowhere at the moment, so nothing was put back", entry.id)));
            }
            values.push((entry, value));
        }
        self.change(&remembered.name, |program| {
            for (entry, value) in &values
            {
                entry.write(program, &names, value).map_err(|why| return AppError::Usage(format!("`{}`: {why}", entry.id)))?;
            }
            return Ok(());
        })?;
        drop(still);
        return Ok(values.len());
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;

    fn entry(id: &str, group: &str, script: Option<&str>) -> Entry
    {
        let at = script.is_none().then(|| return "main+10".to_string());
        return Entry { id: id.to_string(), name: id.to_string(), group: group.to_string(), at, script: script.map(str::to_string), ..Entry::default() };
    }

    #[test]
    fn a_word_means_an_entry_or_a_group_with_all_below_it()
    {
        let entries = vec![entry("money", "Player", None), entry("x", "Player/Place", None), entry("y", "Player/Place", None), entry("players", "Playersx", None), entry("no-damage", "Scripts", Some("[ENABLE]"))];
        let table = Table { entries };
        let meant = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| return (*word).to_string()).collect();
            return meant_entries(&table, &words).map(|entries| return entries.into_iter().map(|entry| return entry.id).collect::<Vec<_>>());
        };
        assert_eq!(meant(&["player/place"]).expect("a group"), ["x", "y"]);
        assert_eq!(meant(&["y", "Player"]).expect("both"), ["y", "money", "x"]);
        assert!(meant(&["Scripts"]).expect_err("no value").to_string().contains("no value"));
        assert!(meant(&["nothing"]).expect_err("unknown").to_string().contains("is no entry"));
    }

    #[test]
    fn values_are_kept_under_a_name_and_forgotten_with_their_key()
    {
        let mut own = OwnTable::default();
        let value = |value: &str| return vec![RememberedValue { entry: "x".to_string(), value: value.to_string() }];
        let id = own.remember("Grove Street", value("1")).expect("kept");
        assert_eq!(id, "grove-street");
        own.remember("grove street!", value("2")).expect("kept in its place");
        assert_eq!(own.remembered.len(), 1);
        assert_eq!(own.remembered_as("Grove Street!").expect("by its name").1.values, value("2"));
        own.set_key(&key_id(&id), Some("F6")).expect("a key");
        assert_eq!(own.hotkeys().next().map(|(id, _)| return of_key_id(id)), Some(Some("grove-street")));
        let text = serde_json::to_string(&own).expect("written");
        assert_eq!(serde_json::from_str::<OwnTable>(&text).expect("read"), own);
        own.forget_remembered("grove-street").expect("forgotten");
        assert!(own.keys.is_empty() && own.remembered.is_empty() && own.forget_remembered("grove-street").is_err());
        assert!(own.remember("?!", value("1")).is_err());
    }
}
