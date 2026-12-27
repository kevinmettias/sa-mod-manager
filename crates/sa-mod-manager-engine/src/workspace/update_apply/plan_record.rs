//! The durable update plan a user reviews: its items and the exact artifacts they bind.

use super::super::update_check::DownloadInfo;
use super::{Serialize, Deserialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdatePlanItem
{
    pub mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_version: Option<String>,
    pub to_version: String,
    pub source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_url: Option<String>,
    pub include: bool,
    pub is_dependency: bool,
    pub(crate) dependency_of: Vec<String>,
    /// Source confidence of the update check that produced this item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f32>,
    /// The exact artifact reviewed: applying uses these, never the current
    /// update cache, so a later check cannot substitute another release.
    #[serde(flatten)]
    pub download: DownloadInfo,
    /// Evaluation of the current mod against the installed game version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compatibility: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdatePlan
{
    pub version: u32,
    pub plan_id: String,
    pub created_unix: u64,
    pub profile: String,
    pub items: Vec<UpdatePlanItem>,
    pub skipped: Vec<String>,
    pub notes: Vec<String>,
}
