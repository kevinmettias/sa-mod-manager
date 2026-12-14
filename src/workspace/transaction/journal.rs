//! The typed, durable journal file wrapper with the manager's error vocabulary and size cap.

use serde::de::DeserializeOwned;
use super::{AppError, MAX_CONTROL_FILE_BYTES, PathBuf, Serialize};

/// A typed, durable journal file. Every transition writes the whole record
/// atomically, so recovery only ever sees a complete state before or after a
/// change. The record primitive lives in the `sa-mod-manager-record-log`
/// crate; this wrapper supplies the manager's error vocabulary and size cap.
pub(crate) struct Journal
{
    pub(super) path: PathBuf,
    pub(super) inner: sa_mod_manager_record_log::Journal,
}

impl Journal
{
    pub(crate) fn new(path: PathBuf) -> Self
    {
        return Self {
            inner: sa_mod_manager_record_log::Journal::new(path.clone()),
            path,
        };
    }

    pub(crate) fn read<RecordType: DeserializeOwned>(
        &self,
        label: &str,
    ) -> Result<Option<RecordType>, AppError>
    {
        return match self.inner.read::<RecordType>(MAX_CONTROL_FILE_BYTES)
        {
            Ok(value) => Ok(value),
            Err(sa_mod_manager_record_log::JournalError::Io(err)) => Err(AppError::from(err)
                .context(format!("read {label} {}", self.path.display()))),
            Err(err) => Err(AppError::Usage(format!("invalid {label}: {err}"))),
        };
    }

    pub(crate) fn write<RecordType: Serialize>(
        &self,
        label: &str,
        value: &RecordType,
    ) -> Result<(), AppError>
    {
        return match self.inner.write(value)
        {
            Ok(()) => Ok(()),
            Err(sa_mod_manager_record_log::JournalError::Serialize(err)) => {
                Err(AppError::Tool(format!("serialize {label}: {err}")))
            }
            Err(err) => Err(AppError::from(std::io::Error::other(format!("{err}"))).context(
                format!("write {label} {}", self.path.display()),
            )),
        };
    }
}
