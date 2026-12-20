//! Errors raised by the GTA SA IMG archive codec.

use std::fmt;
use std::io;

/// A GTA SA IMG archive failure with a user-readable reason.
#[derive(Debug)]
pub enum ImgError
{
    /// A filesystem or OS error surfaced by the standard library.
    Io(io::Error),
    /// A transform or verification step failed after work was attempted.
    Tool(String),
    /// The caller supplied an invalid archive, entry name or output path.
    Usage(String),
    /// A higher-level failure that annotates its underlying cause with the
    /// operation that failed, preserving the original error as the source.
    Context {
        message: String,
        source: Box<ImgError>,
    },
}

impl ImgError
{
    /// Wrap this error with a description of the operation that produced it.
    pub fn context(self, message: impl Into<String>) -> Self
    {
        return ImgError::Context {
            message: message.into(),
            source: Box::new(self),
        };
    }
}

impl fmt::Display for ImgError
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            ImgError::Io(err) => write!(f, "{err}"),
            ImgError::Tool(message) | ImgError::Usage(message) => write!(f, "{message}"),
            ImgError::Context { message, source } => write!(f, "{message}: {source}"),
        };
    }
}

impl std::error::Error for ImgError
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)>
    {
        return match self
        {
            ImgError::Io(err) => Some(err),
            ImgError::Context { source, .. } => Some(source.as_ref()),
            ImgError::Tool(_) | ImgError::Usage(_) => None,
        };
    }
}

impl From<io::Error> for ImgError
{
    fn from(value: io::Error) -> Self
    {
        return ImgError::Io(value);
    }
}

/// Attach operation context to a fallible result, chaining the original error
/// as the source.
pub trait ImgContext<Output>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, ImgError>
    where
        F: FnOnce() -> S,
        S: fmt::Display;
}

impl<Output, Failure> ImgContext<Output> for Result<Output, Failure>
where
    Failure: Into<ImgError>,
{
    fn with_context<F, S>(self, message: F) -> Result<Output, ImgError>
    where
        F: FnOnce() -> S,
        S: fmt::Display,
    {
        return self.map_err(|err| err.into().context(message().to_string()));
    }
}
