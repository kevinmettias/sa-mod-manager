//! Volition codecs: Saints Row 2 and Saints Row: The Third packfiles,
//! navpoints and GEKV textures.

mod lz4_block;
pub mod packfile_rewrite;
pub mod saints_row_2;
pub mod saints_row_3;
pub mod volition_texture;

use std::fmt;

/// A decoded RGBA image a codec produces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapImage
{
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A Volition codec failure with a user-readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError
{
    Usage(String),
    Tool(String),
}

impl fmt::Display for CodecError
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            CodecError::Usage(message) | CodecError::Tool(message) =>
            {
                formatter.write_str(message)
            }
        };
    }
}

impl std::error::Error for CodecError {}

impl From<std::io::Error> for CodecError
{
    fn from(err: std::io::Error) -> Self
    {
        return Self::Usage(err.to_string());
    }
}

/// Adds a descriptive context prefix to an underlying error.
pub trait CodecContext<Output>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, CodecError>
    where
        F: FnOnce() -> S,
        S: Into<String>;
}

impl<Output, Failure: Into<CodecError>> CodecContext<Output> for Result<Output, Failure>
{
    fn with_context<F, S>(self, message: F) -> Result<Output, CodecError>
    where
        F: FnOnce() -> S,
        S: Into<String>,
    {
        return self.map_err(|err| {
            let context: String = message().into();
            return CodecError::Usage(format!("{context}: {}", err.into()));
        });
    }
}

pub(crate) fn read_u32(bytes: &[u8], offset: usize) -> Option<u32>
{
    let end = offset.checked_add(4)?;
    let slice = bytes.get(offset..end)?;
    return Some(u32::from_le_bytes(slice.try_into().ok()?));
}

pub(crate) fn read_u16(bytes: &[u8], offset: usize) -> Option<u16>
{
    let end = offset.checked_add(2)?;
    let slice = bytes.get(offset..end)?;
    return Some(u16::from_le_bytes(slice.try_into().ok()?));
}

pub(crate) mod prelude
{
    pub(crate) use std::collections::{BTreeMap, BTreeSet};
    pub(crate) use std::fs;
    pub(crate) use std::path::{Path, PathBuf};

    pub(crate) use crate::{
        CodecContext, CodecError as AppError, MapImage, read_u16, read_u32,
    };
}
