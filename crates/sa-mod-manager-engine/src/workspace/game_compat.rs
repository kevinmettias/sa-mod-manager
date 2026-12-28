use crate::prelude::*;

mod version_detection;
mod version_record;
mod mod_evaluation;
mod readme_heuristic;

pub(crate) use self::version_detection::detect_game_version_info;
pub use self::version_record::refresh_game_version;
pub use self::version_record::{GameVersionRefresh, read_game_version_info};
pub use self::mod_evaluation::{GameCompatStatus, evaluate_all_game_compat, evaluate_mod_game_compat};
pub use self::mod_evaluation::GameCompatEvaluation;
pub use self::readme_heuristic::apply_readme_compat_heuristic;

/// The canonical installed-version record, persisted so a game update can be
/// detected between sessions and every mod re-evaluated.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GameVersionInfo
{
    pub version: u32,
    pub adapter: String,
    pub variant: String,
    pub display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub numeric_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub build_id: Option<u64>,
    /// The Steam app manifest's `LastUpdated` timestamp, when the install is
    /// Steam-managed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) steam_last_updated: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) steam_app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exe_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exe_fingerprint: Option<String>,
    /// When the record was last written: first found, or found to differ.
    /// A check that finds the same game leaves the file as it is, because
    /// the manager's own state backups copy it and every rewrite is a change.
    pub(crate) detected_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed_unix: Option<u64>,
    pub generation: u64,
    pub evidence: Vec<String>,
}

#[cfg(test)]
mod tests;
