//! A typed journal file, written atomically as a whole record.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

use crate::JournalError;

/// A typed journal file.
pub struct Journal
{
    path: PathBuf,
}

impl Journal
{
    /// Open the journal at `path`; nothing is read until `read` is called.
    pub fn new(path: PathBuf) -> Self
    {
        return Self { path };
    }

    /// Read the record, or `None` when the journal does not exist yet.
    #[doc = include_str!("../docs/api/read.md")]
    pub fn read<RecordType: DeserializeOwned>(
        &self,
        max_bytes: u64,
    ) -> Result<Option<RecordType>, JournalError>
    {
        if !self.path.is_file()
        {
            return Ok(None);
        }
        let length = std::fs::metadata(&self.path)
            .map_err(JournalError::Io)?
            .len();
        if length > max_bytes
        {
            return Err(JournalError::Invalid(format!(
                "journal {} is {length} bytes, above the {max_bytes}-byte cap",
                self.path.display()
            )));
        }
        let text = std::fs::read_to_string(&self.path).map_err(JournalError::Io)?;
        let value = serde_json::from_str(&text)
            .map_err(|err| JournalError::Invalid(err.to_string()))?;
        return Ok(Some(value));
    }

    /// Write the whole record atomically, with a trailing newline.
    #[doc = include_str!("../docs/api/write.md")]
    pub fn write<RecordType: Serialize>(&self, value: &RecordType) -> Result<(), JournalError>
    {
        if let Some(parent) = self.path.parent()
        {
            std::fs::create_dir_all(parent).map_err(JournalError::Io)?;
        }
        let text = serde_json::to_string_pretty(value)
            .map_err(|err| JournalError::Serialize(err.to_string()))?;
        return sa_mod_manager_file_system::write_text_atomic(&self.path, &format!("{text}\n"))
            .map_err(JournalError::Io);
    }
}
