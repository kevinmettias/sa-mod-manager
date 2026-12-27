//! What a save says about itself, in the words of the plugin that read it. The
//! host shows and compares these facts; it does not know what any of them means.

use crate::prelude::{BTreeMap, Serialize};
use serde_json::Value;

/// Named values of a save, such as `money` or `completed`. A stored save set
/// keeps them beside the save's name and slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct SaveFacts(BTreeMap<String, Value>);

impl SaveFacts
{
    pub fn get(&self, name: &str) -> Option<&Value>
    {
        return self.0.get(name);
    }

    /// Every fact that is not empty, by its name.
    pub fn entries(&self) -> impl Iterator<Item = (&str, &Value)>
    {
        return self.0.iter().filter(|(_name, value)| return !value.is_null()).map(|(name, value)| return (name.as_str(), value));
    }

    /// Every fact as its label and its value in words, without the empty ones.
    pub fn lines(&self) -> Vec<(String, String)>
    {
        return self
            .0
            .iter()
            .filter(|(_name, value)| return !value.is_null())
            .map(|(name, value)| return (label(name), shown(value)))
            .collect();
    }

    /// The facts on one line: `completed 3%, money 1200`.
    pub fn summary(&self) -> String
    {
        let shown: Vec<String> =
            self.lines().into_iter().map(|(label, value)| return format!("{label} {value}")).collect();
        return shown.join(", ");
    }

    /// Every fact that `later` or this save has, as label, value here and value
    /// there; `?` stands for one a save does not have.
    pub fn beside(&self, later: &Self) -> Vec<(String, String, String)>
    {
        let mut names: Vec<&String> = self.0.keys().chain(later.0.keys()).collect();
        names.sort();
        names.dedup();
        let value = |facts: &Self, name: &String| {
            return facts.0.get(name).filter(|value| return !value.is_null()).map(shown);
        };
        return names
            .into_iter()
            .filter_map(|name| {
                let (before, after) = (value(self, name), value(later, name));
                if before.is_none() && after.is_none()
                {
                    return None;
                }
                let unknown = || return "?".to_string();
                return Some((label(name), before.unwrap_or_else(unknown), after.unwrap_or_else(unknown)));
            })
            .collect();
    }

    /// [`Self::beside`] on one line: `completed 3% -> 4%, money 1200 -> 900`.
    pub fn progress(&self, later: &Self) -> String
    {
        let shown: Vec<String> = self
            .beside(later)
            .into_iter()
            .map(|(label, before, after)| return format!("{label} {before} -> {after}"))
            .collect();
        return shown.join(", ");
    }
}

fn label(name: &str) -> String
{
    return name.replace('_', " ");
}

/// A value in words: text without its quotes, a list by its length.
pub fn shown(value: &Value) -> String
{
    return match value
    {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "yes".to_string(),
        Value::Bool(false) => "no".to_string(),
        Value::Array(items) => format!("{} listed", items.len()),
        other => other.to_string(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn facts(text: &str) -> SaveFacts
    {
        return serde_json::from_str(text).expect("facts");
    }

    #[test]
    fn a_fact_is_shown_by_the_name_its_plugin_gave_it()
    {
        let before = facts(r#"{"money":1200,"stars_found":3,"note":null}"#);
        let after = facts(r#"{"money":900,"chapter":"Two"}"#);
        assert_eq!(before.summary(), "money 1200, stars found 3");
        assert_eq!(before.progress(&after), "chapter ? -> Two, money 1200 -> 900, stars found 3 -> ?");
        assert_eq!(facts("{}").progress(&facts("{}")), "");
    }
}
