//! The durable update plan a user reviews: its items and the exact artifacts they bind.

use super::super::update_check::DownloadInfo;
use super::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdatePlanItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) from_version: Option<String>,
    pub(crate) to_version: String,
    pub(crate) source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    pub(crate) include: bool,
    pub(crate) is_dependency: bool,
    pub(crate) dependency_of: Vec<String>,
    /// Source confidence of the update check that produced this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<f32>,
    /// The exact artifact reviewed: applying uses these, never the current
    /// update cache, so a later check cannot substitute another release.
    #[serde(flatten)]
    pub(crate) download: DownloadInfo,
    /// Evaluation of the current mod against the installed game version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) compatibility: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdatePlan
{
    pub(crate) version: u32,
    pub(crate) plan_id: String,
    pub(crate) created_unix: u64,
    pub(crate) profile: String,
    pub(crate) items: Vec<UpdatePlanItem>,
    pub(crate) skipped: Vec<String>,
    pub(crate) notes: Vec<String>,
}
