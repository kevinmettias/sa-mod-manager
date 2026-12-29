//! What every layer of the mod manager shares: errors, contained paths, file
//! names, dates and atomic writes. Nothing here knows a game, a package or a
//! profile.

pub mod app_error;
pub mod at_once;
pub mod atomic;
pub mod byte_sizes;
pub mod datetime;
pub mod escape;
pub mod names;
pub mod package_path;
pub mod sentences;
pub mod state;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

mod prelude
{
    pub(crate) use crate::app_error::{AppError, ErrorContext};
    
    #[cfg(test)]
    pub(crate) use crate::escape::unix_now;
    #[cfg(test)]
    pub(crate) use crate::test_support::FixtureValue;
    pub(crate) use std::ffi::OsStr;
    pub(crate) use std::path::{Path, PathBuf};
    pub(crate) use std::time::{SystemTime, UNIX_EPOCH};
    pub(crate) use std::{fmt, fs, io};
    #[cfg(test)]
    pub(crate) use std::env;
}
