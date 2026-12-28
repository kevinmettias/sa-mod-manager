//! `early` in `progress.toml`: what happens when an item is done in a save whose
//! story does not offer it yet.
//!
//! - `early = "..."`: it is risky, and this is why.
//! - `early = { level = "stops", reason = "..." }`: it must never be.
//! - `early = { level = "note", reason = "..." }`: it is good to know and no more.
//! - `early = { level = "fine" }`: nothing happens, so nothing is said.
//!
//! Without it, having something done that the story does not offer yet is risky.

use crate::prelude::*;
use super::change_check::FindingLevel;

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum EarlySchema
{
    Reason(String),
    Told(ToldEarly),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ToldEarly
{
    level: EarlyLevel,
    reason: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum EarlyLevel
{
    Fine,
    Note,
    Risky,
    Stops,
}

/// What a package says of an item that is done too early.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Early
{
    /// Nothing for an item that may be done at any time.
    pub(super) level: Option<FindingLevel>,
    pub(super) reason: Option<String>,
}

impl Default for Early
{
    fn default() -> Self
    {
        return Self { level: Some(FindingLevel::Risky), reason: None };
    }
}

impl EarlySchema
{
    pub(super) fn resolve(&self) -> Result<Early, String>
    {
        let (level, reason) = match self
        {
            Self::Reason(reason) => (EarlyLevel::Risky, Some(reason)),
            Self::Told(told) => (told.level, told.reason.as_ref()),
        };
        if reason.is_some_and(|reason| return reason.trim().is_empty())
        {
            return Err("has an empty reason in `early`".to_string());
        }
        if level == EarlyLevel::Stops && reason.is_none()
        {
            return Err("needs a `reason` in `early`, which stops a change".to_string());
        }
        let level = match level
        {
            EarlyLevel::Fine => None,
            EarlyLevel::Note => Some(FindingLevel::Note),
            EarlyLevel::Risky => Some(FindingLevel::Risky),
            EarlyLevel::Stops => Some(FindingLevel::Stops),
        };
        return Ok(Early { level, reason: reason.cloned() });
    }
}
