//! A typed, durable journal record extracted for reuse by XVPE.
//!
//! A journal is one JSON record written atomically as a whole. Callers decide
//! the record type and label; recovery only ever sees a complete state before
//! or after a change. The size cap is supplied by the caller so a corrupt or
//! oversized control file fails cleanly instead of being read whole.

use serde::{Serialize, de::DeserializeOwned};
use std::path::PathBuf;

/// A typed journal file.
pub struct Journal
{
    path: PathBuf,
}

/// Why a journal read or write failed.
#[derive(Debug)]
pub enum JournalError
{
    /// The file could not be read or written.
    Io(std::io::Error),
    /// The record could not be serialized.
    Serialize(String),
    /// The file is not valid JSON for the expected record, or is too large.
    Invalid(String),
}

impl std::fmt::Display for JournalError
{
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        return match self
        {
            JournalError::Io(err) => write!(formatter, "{err}"),
            JournalError::Serialize(err) => write!(formatter, "serialize record: {err}"),
            JournalError::Invalid(err) => write!(formatter, "{err}"),
        };
    }
}

impl std::error::Error for JournalError {}

impl Journal
{
    pub fn new(path: PathBuf) -> Self
    {
        return Self { path };
    }

    /// Read the record, or `None` when the journal does not exist yet.
    pub fn read<T: DeserializeOwned>(
        &self,
        max_bytes: u64,
    ) -> Result<Option<T>, JournalError>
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
    pub fn write<T: Serialize>(&self, value: &T) -> Result<(), JournalError>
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

#[cfg(test)]
mod tests
{
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize, Serialize, PartialEq, Debug)]
    struct Record
    {
        state: String,
        count: u32,
    }

    fn fixture(name: &str) -> PathBuf
    {
        return std::env::temp_dir().join(format!(
            "sa-mod-manager-record-log-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or_default()
        ));
    }

    #[test]
    fn round_trips_and_reports_a_missing_journal()
    {
        let root = fixture("roundtrip");
        let path = root.join("record.json");
        let journal = Journal::new(path.clone());
        assert!(journal.read::<Record>(1024).expect("missing read").is_none());
        let record = Record {
            state: "running".to_string(),
            count: 2,
        };
        journal.write(&record).expect("write");
        assert_eq!(journal.read::<Record>(1024).expect("read"), Some(record));
        assert!(
            journal.read::<Record>(4).is_err(),
            "an oversized journal is refused"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }
}
