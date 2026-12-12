//! A typed, durable journal record extracted for reuse by XVPE.
//!
//! A journal is one JSON record written atomically as a whole. Callers decide
//! the record type and label; recovery only ever sees a complete state before
//! or after a change. The size cap is supplied by the caller so a corrupt or
//! oversized control file fails cleanly instead of being read whole.

mod journal;
mod journal_error;

pub use journal::Journal;
pub use journal_error::JournalError;

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the journal read under judgment is what these name.
    const SAMPLE_CAP: u64 = 1024;
    const SMALL_CAP: u64 = 4;
    const SAMPLE_COUNT: u32 = 2;
    use serde::{Deserialize, Serialize};
    use std::path::PathBuf;

    #[derive(Deserialize, Serialize, PartialEq, Debug)]
    struct Record
    {
        state: String,
        count: u32,
    }

    #[test]
    fn round_trips_and_reports_a_missing_journal()
    {
        let root = test_fixture("roundtrip");
        let path = root.join("record.json");
        let journal = Journal::new(path.clone());
        assert!(journal.read::<Record>(SAMPLE_CAP).expect("missing read").is_none());
        let record = Record {
            state: "running".to_string(),
            count: SAMPLE_COUNT,
        };
        journal.write(&record).expect("the journal file was created by the fixture and is writable");
        assert_eq!(journal.read::<Record>(SAMPLE_CAP).expect("read"), Some(record));
        assert!(
            journal.read::<Record>(SMALL_CAP).is_err(),
            "an oversized journal is refused"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }

    fn test_fixture(name: &str) -> PathBuf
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
}
