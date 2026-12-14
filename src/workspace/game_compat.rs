use crate::prelude::*;

mod version_detection;
mod version_record;
mod mod_evaluation;
mod readme_heuristic;

pub(crate) use self::version_detection::detect_game_version_info;
pub(crate) use self::version_record::{read_game_version_info, refresh_game_version};
pub(crate) use self::mod_evaluation::{
    GameCompatEvaluation, GameCompatStatus, evaluate_all_game_compat, evaluate_mod_game_compat,
};
pub(crate) use self::readme_heuristic::apply_readme_compat_heuristic;
#[cfg(test)]
pub(crate) use self::readme_heuristic::compat_from_readme_text;

/// The canonical installed-version record, persisted so a game update can be
/// detected between sessions and every mod re-evaluated.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct GameVersionInfo
{
    pub(crate) version: u32,
    pub(crate) adapter: String,
    pub(crate) variant: String,
    pub(crate) display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numeric_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) build_id: Option<u64>,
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
    pub(crate) detected_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed_unix: Option<u64>,
    pub(crate) generation: u64,
    pub(crate) evidence: Vec<String>,
}

#[cfg(test)]
mod tests;
