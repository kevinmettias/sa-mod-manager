//! Manual marks for items a save does not record; stored apart from
//! save-derived state and applied only when the save leaves an item unknown.

use crate::prelude::*;

/// Hand marks keyed by category id and item id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ManualMarks
{
    entries: BTreeMap<String, bool>,
}

impl ManualMarks
{
    pub(crate) fn mark(&mut self, category: &str, item: &str, done: bool)
    {
        let key = mark_key(category, item);
        self.entries.insert(key, done);
    }

    pub(crate) fn get(&self, category: &str, item: &str) -> Option<bool>
    {
        let key = mark_key(category, item);
        return self.entries.get(&key).copied();
    }
}

fn mark_key(category: &str, item: &str) -> String
{
    return format!("{category}/{item}");
}
