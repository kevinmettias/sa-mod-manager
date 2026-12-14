//! The durable update batch: each item's outcome, rollback key and the batch's snapshot and environment.

use super::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateBatchItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_version: Option<String>,
    pub(crate) to_version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) captured_key: Option<String>,
    /// SHA-256 of the archive actually authorized for this item's import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) archive_sha256: Option<String>,
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
    /// Whether the item reached its import, the step that changes the mod.
    /// `Some(false)` proves it changed nothing (it failed earlier, on its
    /// archive say), so a rollback leaves it alone. Absent in batches written
    /// before this was recorded, which are rolled back as if it had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reached_import: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateBatch
{
    pub(crate) version: u32,
    pub(crate) batch_id: String,
    pub(crate) plan_id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    /// The profile's manifest hash captured when the batch started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) profile_revision: Option<String>,
    pub(crate) items: Vec<UpdateBatchItem>,
    pub(crate) status: String,
    /// The pre-update profile bundle snapshot, restored by a batch rollback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) snapshot: Option<String>,
    /// The environment root rebuilt by the active deployment engine, when one
    /// was built for the active profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) environment_root: Option<String>,
    pub(crate) notes: Vec<String>,
}
