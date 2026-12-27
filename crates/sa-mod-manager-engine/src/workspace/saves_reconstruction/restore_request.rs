//! What a package's plugin is told before saves are put back: the same for a snapshot and for a
//! revision of a save set, so a plugin reads one request.

use crate::prelude::{AppError, Serialize};

#[derive(Serialize)]
pub(crate) struct SaveRestoreRequest<'a>
{
    /// The snapshot or the revision that is put back.
    pub snapshot: &'a str,
    /// The profile a snapshot was made for. A save set belongs to none.
    pub profile: Option<&'a str>,
    /// The save set the revision is from.
    pub set: Option<&'a str>,
    /// Why the snapshot or the revision was made.
    pub reason: &'a str,
    pub force: bool,
    /// The folders the saves go to.
    pub roots: Vec<RestoredRoot<'a>>,
    pub files: Vec<RestoredSave<'a>>,
}

#[derive(Serialize)]
pub(crate) struct RestoredRoot<'a>
{
    pub path: String,
    /// What tells several folders apart; empty when there is only one.
    pub label: &'a str,
}

#[derive(Serialize)]
pub(crate) struct RestoredSave<'a>
{
    pub name: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
}

impl SaveRestoreRequest<'_>
{
    pub fn payload(&self) -> Result<serde_json::Value, AppError>
    {
        return serde_json::to_value(self)
            .map_err(|err| return AppError::Tool(format!("describe the saves to restore: {err}")));
    }
}
