//! Errors raised by the GTA SA save codec.

use std::fmt;
use std::io;

/// A GTA SA save failure with a user-readable reason.
#[derive(Debug)]
pub enum SaveError
{
    /// A filesystem or OS error surfaced by the standard library.
    Io(io::Error),
    /// A write or verification step failed after work was attempted.
    Tool(String),
    /// The caller supplied an invalid save, field value or output path.
    Usage(String),
    /// A higher-level failure that annotates its underlying cause with the
    /// operation that failed, preserving the original error as the source.
    Context {
        message: String,
        source: Box<SaveError>,
    },
}

impl SaveError
{
    /// Wrap this error with a description of the operation that produced it.
    pub fn context(self, message: impl Into<String>) -> Self
    {
        return SaveError::Context {
            message: message.into(),
            source: Box::new(self),
        };
    }
}

impl fmt::Display for SaveError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            SaveError::Io(err) => write!(f, "{err}"),
            SaveError::Tool(message) | SaveError::Usage(message) => write!(f, "{message}"),
            SaveError::Context { message, source } => write!(f, "{message}: {source}"),
        };
    }
}

impl std::error::Error for SaveError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        return match self
        {
            SaveError::Io(err) => Some(err),
            SaveError::Context { source, .. } => Some(source.as_ref()),
            SaveError::Tool(_) | SaveError::Usage(_) => None,
        };
    }
}

impl From<io::Error> for SaveError
{
    fn from(value: io::Error) -> Self
    {
        return SaveError::Io(value);
    }
}

/// Attach operation context to a fallible result, chaining the original error
/// as the source.
pub trait SaveContext<Output>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, SaveError>
    where
        F: FnOnce() -> S,
        S: fmt::Display;
}

impl<Output, Failure> SaveContext<Output> for Result<Output, Failure>
where
    Failure: Into<SaveError>,
{
    fn with_context<F, S>(self, message: F) -> Result<Output, SaveError>
    where
        F: FnOnce() -> S,
        S: fmt::Display,
    {
        return self.map_err(|err| err.into().context(message().to_string()));
    }
}
