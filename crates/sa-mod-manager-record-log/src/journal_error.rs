//! Why a journal read or write failed.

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

impl std::error::Error for JournalError
{
}
