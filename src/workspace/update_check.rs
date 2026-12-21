use crate::prelude::*;

mod mod_scan;
mod source_resolution;
mod nexus_domain;
mod comparison_labels;
mod installed_version;
mod result_cache;
mod required_dependencies;

use self::mod_scan::check_updates_internal;
use self::source_resolution::{
    SourceLookup, resolve_github_source, resolve_manual_source, resolve_nexus_source, resolve_page_source,
};
pub(crate) use self::nexus_domain::default_nexus_domain;
use self::comparison_labels::{resolved_scheme, scheme_label, status_label};
pub(crate) use self::installed_version::{installed_release_version, recorded_version};
pub(crate) use self::result_cache::{forget_update_cache, read_update_cache};
use self::result_cache::{forget_cached_result, write_cache, write_cache_index};
pub(crate) use self::required_dependencies::required_dependency_ids;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct DownloadInfo
{
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) size: Option<u64>,
}

/// One mod's update-check result. `relation` is the raw version comparison;
/// `status` is the user-facing classification.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct UpdateCheckItem
{
    pub(crate) mod_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) current_version: Option<String>,
    pub(crate) latest_version: String,
    pub(crate) scheme: String,
    pub(crate) relation: VersionRelation,
    pub(crate) status: String,
    pub(crate) source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    #[serde(flatten)]
    pub(crate) download: DownloadInfo,
    /// Why the provider believes this is the version (release, file, or page
    /// scan evidence).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) evidence: Option<String>,
    /// 1.0 for an explicit provider response, lower for a page scan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<f32>,
    pub(crate) checked_unix: u64,
}

impl UpdateCheckItem
{
    /// Whether this check found a newer release. Decisions use the typed
    /// relation; `status` is the user-facing presentation text.
    pub(crate) fn update_available(&self) -> bool
    {
        return self.relation == VersionRelation::Newer;
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateCheckReport
{
    pub(crate) version: u32,
    pub(crate) checked_unix: u64,
    pub(crate) items: Vec<UpdateCheckItem>,
    /// Mods not queried, with the reason (no source, unconfirmed, unsupported
    /// provider, pinned, ignored).
    pub(crate) skipped: Vec<String>,
    pub(crate) errors: Vec<String>,
}

/// Check every imported mod that declares a confirmed manual update source.
/// Providers that need the network are added separately; this function is the
/// offline core and the shared result shape.
pub(crate) fn check_updates(game_root: &Path) -> Result<UpdateCheckReport, AppError>
{
    return check_updates_internal(game_root, None, None);
}

/// Check every mod, or only `only` when given. A filtered check still caches
/// its result the same way, so the UI badge for that mod updates.
pub(crate) fn check_updates_matching(
    game_root: &Path,
    only: Option<&str>,
) -> Result<UpdateCheckReport, AppError>
{
    return check_updates_internal(game_root, only, None);
}

/// Check only the members of one profile (`update_check_scope = "profile"`).
pub(crate) fn check_updates_in_profile(
    game_root: &Path,
    profile_name: &str,
) -> Result<UpdateCheckReport, AppError>
{
    ensure_state(game_root)?;
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{}.json", safe_name(profile_name)));
    let profile = read_profile_json(&path).map_err(|err| {
        AppError::Usage(format!(
            "profile `{profile_name}` is not readable: {err}"
        ))
    })?;
    let members: BTreeSet<String> = profile
        .mods
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    return check_updates_internal(game_root, None, Some(&members));
}

#[cfg(test)]
mod tests;
