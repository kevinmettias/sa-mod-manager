use crate::prelude::*;

/// A name-only match is low confidence.
const NAME_MATCH_CONFIDENCE: f32 = 0.4;
/// Fixture values: the update cache under judgment is what this names.
#[cfg(test)]
const SAMPLE_CHECKED_UNIX: u64 = 5;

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
    pub(crate) relation: String,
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

fn scheme_label(config: &ModConfigJson, current: &str, latest: &str) -> String
{
    if let Some(scheme) = &config.version_scheme
    {
        return scheme.clone();
    }
    return match infer_version_scheme(current, latest)
    {
        VersionScheme::Numeric => "numeric".to_string(),
        VersionScheme::Semver => "semver".to_string(),
        VersionScheme::Calver => "calver".to_string(),
        VersionScheme::BuildId => "build-id".to_string(),
        VersionScheme::Unknown => "unknown".to_string(),
    };
}

/// Nexus game-domain mapping used when a mod does not name one explicitly.
/// The user can override with `update source --nexus-game`.
pub(crate) fn default_nexus_domain(game_root: &Path) -> Option<&'static str>
{
    let install = discover_install_at(game_root)?;
    return Some(match install.adapter
    {
        GameAdapterId::GtaSa => "gtasanandreas",
        GameAdapterId::GtaIv => "gta4",
        GameAdapterId::GtaV => "gta5",
        GameAdapterId::SaintsRow2 => "saintsrow2",
        GameAdapterId::SaintsRow3 => "saintsrowthethird",
        GameAdapterId::SaintsRow3Remastered => "saintsrowthethirdremastered",
    });
}

fn parse_scheme(label: &str) -> VersionScheme
{
    return match label
    {
        "manual" | "unknown" => VersionScheme::Unknown,
        other => version_scheme_from_label(other),
    };
}

fn relation_label(relation: VersionRelation) -> &'static str
{
    return match relation
    {
        VersionRelation::Newer => "newer",
        VersionRelation::Same => "same",
        VersionRelation::Older => "older",
        VersionRelation::Unknown => "unknown",
    };
}

fn status_label(current: Option<&str>, relation: VersionRelation) -> &'static str
{
    if current.is_none()
    {
        return "needs-version";
    }
    return match relation
    {
        VersionRelation::Newer => "update-available",
        VersionRelation::Same => "up-to-date",
        VersionRelation::Older => "installed-newer",
        VersionRelation::Unknown => "unknown",
    };
}

/// Drop a mod's cached update result: it no longer describes the mod (its
/// checks are pinned, ignored or without a source, or the version it compared
/// has since been replaced). The summary index is rewritten by the caller,
/// or by [`forget_update_cache`].
fn forget_cached_result(game_root: &Path, mod_id: &str)
{
    let path = state_directory(game_root)
        .join("update")
        .join("cache")
        .join(format!("{}.json", safe_name(mod_id)));
    if path.is_file()
        && let Err(err) = fs::remove_file(&path)
    {
        log_warn!("could not drop the cached update result for {mod_id}: {err}");
    }
}

/// Drop a mod's cached update result and rewrite the summary index, so no
/// badge or panel reports a result for a version the mod no longer has.
pub(crate) fn forget_update_cache(game_root: &Path, mod_id: &str)
{
    forget_cached_result(game_root, mod_id);
    write_cache_index(game_root);
}

fn write_cache(game_root: &Path, item: &UpdateCheckItem)
{
    let dir = state_directory(game_root).join("update").join("cache");
    if let Err(err) = fs::create_dir_all(&dir)
    {
        log_warn!("could not create update cache directory: {err}");
        return;
    }
    let path = dir.join(format!("{}.json", safe_name(&item.mod_id)));
    let body = serde_json::json!({
        "version": 1,
        "checked_unix": item.checked_unix,
        "item": item,
    });
    let Ok(text) = serde_json::to_string_pretty(&body) else {
        return;
    };
    if let Err(err) = write_text_atomic(&path, &format!("{text}\n"))
    {
        log_warn!("could not write update cache {}: {err}", path.display());
    }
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

/// One provider's version and download identity.
struct ProviderResolution
{
    latest: String,
    page_url: Option<String>,
    download: DownloadTarget,
    evidence: Option<String>,
    confidence: Option<f32>,
}

/// The download a resolved provider version points at, when it has one.
struct DownloadTarget
{
    url: Option<String>,
    name: Option<String>,
    sha256: Option<String>,
    size: Option<u64>,
}

/// The outcome of asking one provider for a version.
enum SourceLookup
{
    Resolved(ProviderResolution),
    Skipped(String),
    Failed(String),
}


/// Resolve a manually maintained version source.
fn resolve_manual_source(config: &ModConfigJson, source: &ModUpdateSource) -> SourceLookup
{
let Some(latest) = source
                        .manual_latest_version
                        .as_deref()
                        .map(str::trim)
                        .filter(|latest| !latest.is_empty())
                    else {
                        return SourceLookup::Skipped(format!(
                            "{}: manual source has no latest version",
                            config.id
                        ));
                    };
    return SourceLookup::Resolved(ProviderResolution {
        latest: latest.to_string(),
        page_url: source.page_url.clone(),
        download: DownloadTarget {
            url: None,
            name: None,
            sha256: None,
            size: None,
        },
        evidence: None,
        confidence: None,
    });
}

/// Resolve the newest matching GitHub release and asset.
fn resolve_github_source(config: &ModConfigJson, source: &ModUpdateSource) -> SourceLookup
{
let owner = source
                        .github_owner
                        .as_deref()
                        .map(str::trim)
                        .filter(|owner| !owner.is_empty());
                    let repo = source
                        .github_repo
                        .as_deref()
                        .map(str::trim)
                        .filter(|repo| !repo.is_empty());
                    let (Some(owner), Some(repo)) = (owner, repo) else {
                        return SourceLookup::Skipped(format!(
                            "{}: GitHub source needs owner/repo",
                            config.id
                        ));
                    };
                    let allow_prerelease = config
                        .update_policy
                        .as_ref()
                        .map(|policy| policy.allow_prerelease)
                        .unwrap_or(false);
                    let prerelease = if allow_prerelease
                    {
                        super::update_provider::PrereleaseAllowance::Allow
                    }
                    else
                    {
                        super::update_provider::PrereleaseAllowance::StableOnly
                    };
                    let release = match super::update_provider::fetch_github_release_matching(
                        owner,
                        repo,
                        source.tag_pattern.as_deref(),
                        prerelease,
                    ) {
                        Ok(release) => release,
                        Err(err) => {
                            return SourceLookup::Failed(format!("{}: {err}", config.id));
                        }
                    };
                    let asset = super::update_provider::select_github_asset(
                        &release,
                        source.asset_pattern.as_deref(),
                    );
                    if asset.is_none()
                        && let Some(pattern) = source.asset_pattern.as_deref().map(str::trim).filter(|pattern| !pattern.is_empty())
                    {
                        return SourceLookup::Failed(format!(
                            "{}: no asset of release {} matches `{pattern}`; update the source's asset pattern",
                            config.id, release.tag
                        ));
                    }
    return SourceLookup::Resolved(ProviderResolution {
        latest: release.tag.clone(),
        page_url: release.page_url.clone().or_else(|| source.page_url.clone()),
        download: DownloadTarget {
            url: asset.map(|asset| asset.url.clone()),
            name: asset.map(|asset| asset.name.clone()),
            sha256: asset.and_then(|asset| asset.sha256.clone()),
            size: asset.and_then(|asset| asset.size),
        },
        evidence: None,
        confidence: None,
    });
}

/// Resolve the newest Nexus release for the source.
fn resolve_nexus_source(config: &ModConfigJson, source: &ModUpdateSource, game_root: &Path) -> SourceLookup
{
let Some(mod_id) = source.nexus_mod_id else {
                        return SourceLookup::Skipped(format!(
                            "{}: Nexus source needs --nexus-id",
                            config.id
                        ));
                    };
                    let domain = source
                        .nexus_game
                        .as_deref()
                        .map(str::trim)
                        .filter(|domain| !domain.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            default_nexus_domain(game_root).map(str::to_string)
                        });
                    let Some(domain) = domain else {
                        return SourceLookup::Skipped(format!(
                            "{}: Nexus game domain unknown; set --nexus-game",
                            config.id
                        ));
                    };
                    let key = super::credentials::nexus_api_key().value;
                    let Some(key) = key else {
                        return SourceLookup::Skipped(format!(
                            "{}: Nexus API key not configured; run `update auth set`",
                            config.id
                        ));
                    };
                    let release = match super::update_provider::fetch_nexus_release(
                        &domain, mod_id, &key,
                    ) {
                        Ok(release) => release,
                        Err(err) => {
                            return SourceLookup::Failed(format!("{}: {err}", config.id));
                        }
                    };
                    log_debug!(
                        "Nexus release {} ({}) for {}; file {}; manual={}",
                        release.version,
                        release.name.as_deref().unwrap_or(""),
                        config.id,
                        release
                            .file
                            .as_ref()
                            .and_then(|file| file.version.as_deref())
                            .unwrap_or(""),
                        release.manual
                    );
    return SourceLookup::Resolved(ProviderResolution {
        latest: release.version.clone(),
        page_url: Some(release.page_url.clone()),
        download: DownloadTarget {
            url: release.download_url.clone(),
            name: release.file.as_ref().map(|file| file.name.clone()),
            sha256: None,
            size: release.file.as_ref().and_then(|file| file.size),
        },
        evidence: None,
        confidence: None,
    });
}

/// Resolve a version from a cached or fetched page.
fn resolve_page_source(config: &ModConfigJson, source: &ModUpdateSource, game_root: &Path) -> SourceLookup
{
let Some(url) = source
                        .page_url
                        .as_deref()
                        .map(str::trim)
                        .filter(|url| !url.is_empty())
                    else {
                        return SourceLookup::Skipped(format!(
                            "{}: page source needs --url",
                            config.id
                        ));
                    };
                    let cached = super::update_provider::read_page_cache(
                        game_root,
                        url,
                        source.version_pattern.as_deref(),
                    );
                    let page = match super::update_provider::fetch_page_version(
                        url,
                        source.version_pattern.as_deref(),
                        cached.as_ref(),
                    ) {
                        Ok(page) => page,
                        Err(err) => {
                            return SourceLookup::Failed(format!("{}: {err}", config.id));
                        }
                    };
                    if let Err(err) = super::update_provider::write_page_cache(
                        game_root,
                        url,
                        source.version_pattern.as_deref(),
                        &page,
                    )
                    {
                        log_warn!("could not cache page source for {}: {err}", config.id);
                    }
                    log_debug!(
                        "page source {} reports {} ({})",
                        config.id,
                        page.version,
                        page.evidence
                    );


    return SourceLookup::Resolved(ProviderResolution {
        latest: page.version,
        page_url: Some(url.to_string()),
        download: DownloadTarget {
            url: None,
            name: None,
            sha256: None,
            size: None,
        },
        evidence: Some(page.evidence.clone()),
        confidence: Some(NAME_MATCH_CONFIDENCE),
    });
}
