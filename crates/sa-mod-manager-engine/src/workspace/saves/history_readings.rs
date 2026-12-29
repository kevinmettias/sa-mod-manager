//! What the saves of a history say. There are dozens of them, none needs another one to be
//! read, and so they are read side by side.

use super::history_progress::SaveReading;
use super::save_history::{KeptSave, SaveHistory};
use super::save_place::SavePlace;
use sa_mod_manager_foundation::at_once::each_of;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// The saves that were read, by their content: a game writes over its files, and a copy that
/// was taken without a new save in between says the same once more.
#[derive(Clone, Debug, Default)]
pub struct HistoryReadings
{
    read: BTreeMap<String, Arc<SaveReading>>,
    /// Why the others could not be read the last time.
    failed: BTreeMap<String, String>,
}

impl HistoryReadings
{
    /// Read the saves of `history` that are not known yet. One that could not be read is
    /// tried again.
    pub fn follow(&mut self, history: &SaveHistory, codec_root: &Path)
    {
        self.failed.clear();
        let unread = history.saves().iter().filter(|kept| return !self.read.contains_key(&kept.identity));
        let unread: BTreeMap<&str, &SavePlace> = unread.map(|kept| return (kept.identity.as_str(), &kept.place)).collect();
        let unread: Vec<(&str, &SavePlace)> = unread.into_iter().collect();
        let read = each_of(&unread, |(_, place)| return SaveReading::of(place, codec_root).map_err(|error| return error.to_string()));
        for ((identity, _), reading) in unread.into_iter().zip(read)
        {
            match reading
            {
                Ok(reading) => _ = self.read.insert(identity.to_string(), Arc::new(reading)),
                Err(reason) => _ = self.failed.insert(identity.to_string(), reason),
            }
        }
    }

    /// What this save says, or why that is not known.
    pub fn of(&self, kept: &KeptSave) -> Result<Arc<SaveReading>, String>
    {
        let failure = || return self.failed.get(&kept.identity).cloned().unwrap_or_else(|| return "it was not read".to_string());
        return self.read.get(&kept.identity).cloned().ok_or_else(failure);
    }
}
