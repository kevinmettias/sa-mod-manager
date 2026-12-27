//! What a package's plugin is told before saves are put back: the same for a snapshot and for a
//! revision of a save set, so a plugin reads one request.

use crate::prelude::{AppError, Serialize};

#[derive(Serialize)]
pub(crate) struct SaveRestoreRequest<'a>
{
    /// The snapshot or the revision that is put back.
    pub(crate) snapshot: &'a str,
    /// The profile a snapshot was made for. A save set belongs to none.
    pub(crate) profile: Option<&'a str>,
    /// The save set the revision is from.
    pub(crate) set: Option<&'a str>,
    /// Why the snapshot or the revision was made.
    pub(crate) reason: &'a str,
    pub(crate) force: bool,
    /// The folders the saves go to.
    pub(crate) roots: Vec<RestoredRoot<'a>>,
    pub(crate) files: Vec<RestoredSave<'a>>,
}

#[derive(Serialize)]
pub(crate) struct RestoredRoot<'a>
{
    pub(crate) path: String,
    /// What tells several folders apart; empty when there is only one.
    pub(crate) label: &'a str,
}

#[derive(Serialize)]
pub(crate) struct RestoredSave<'a>
{
    pub(crate) name: &'a str,
    pub(crate) bytes: u64,
    pub(crate) sha256: &'a str,
}

impl SaveRestoreRequest<'_>
{
    pub(crate) fn payload(&self) -> Result<serde_json::Value, AppError>
    {
        return serde_json::to_value(self)
            .map_err(|err| return AppError::Tool(format!("describe the saves to restore: {err}")));
    }
}
