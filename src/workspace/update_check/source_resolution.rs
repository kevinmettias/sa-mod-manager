//! Asks one update provider (manual, GitHub, Nexus or a scanned page) for the newest version and its download.

use super::{log_debug, log_warn, ModConfigJson, ModUpdateSource, Path, default_nexus_domain};

/// A name-only match is low confidence.
pub(super) const NAME_MATCH_CONFIDENCE: f32 = 0.4;

/// One provider's version and download identity.
pub(super) struct ProviderResolution
{
    pub(super) latest: String,
    pub(super) page_url: Option<String>,
    pub(super) download: DownloadTarget,
    pub(super) evidence: Option<String>,
    pub(super) confidence: Option<f32>,
}

/// The download a resolved provider version points at, when it has one.
pub(super) struct DownloadTarget
{
    pub(super) url: Option<String>,
    pub(super) name: Option<String>,
    pub(super) sha256: Option<String>,
    pub(super) size: Option<u64>,
}

/// The outcome of asking one provider for a version.
pub(super) enum SourceLookup
{
    Resolved(ProviderResolution),
    Skipped(String),
    Failed(String),
}

/// Resolve a manually maintained version source.
pub(super) fn resolve_manual_source(config: &ModConfigJson, source: &ModUpdateSource) -> SourceLookup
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
pub(super) fn resolve_github_source(config: &ModConfigJson, source: &ModUpdateSource) -> SourceLookup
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
                        super::super::update_provider::PrereleaseAllowance::Allow
                    }
                    else
                    {
                        super::super::update_provider::PrereleaseAllowance::StableOnly
                    };
                    let release = match super::super::update_provider::fetch_github_release_matching(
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
                    let asset = match super::super::update_provider::select_github_asset(
                        &release,
                        source.asset_pattern.as_deref(),
                    ) {
                        Ok(asset) => asset,
                        Err(reason) => {
                            return SourceLookup::Failed(format!("{}: {reason}", config.id));
                        }
                    };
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
pub(super) fn resolve_nexus_source(config: &ModConfigJson, source: &ModUpdateSource, game_root: &Path) -> SourceLookup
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
                            default_nexus_domain(game_root)
                        });
                    let Some(domain) = domain else {
                        return SourceLookup::Skipped(format!(
                            "{}: Nexus game domain unknown; set --nexus-game",
                            config.id
                        ));
                    };
                    let key = super::super::credentials::nexus_api_key().value;
                    let Some(key) = key else {
                        return SourceLookup::Skipped(format!(
                            "{}: Nexus API key not configured; run `update auth set`",
                            config.id
                        ));
                    };
                    let release = match super::super::update_provider::fetch_nexus_release(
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
pub(super) fn resolve_page_source(config: &ModConfigJson, source: &ModUpdateSource, game_root: &Path) -> SourceLookup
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
                    let cached = super::super::update_provider::read_page_cache(
                        game_root,
                        url,
                        source.version_pattern.as_deref(),
                    );
                    let page = match super::super::update_provider::fetch_page_version(
                        url,
                        source.version_pattern.as_deref(),
                        cached.as_ref(),
                    ) {
                        Ok(page) => page,
                        Err(err) => {
                            return SourceLookup::Failed(format!("{}: {err}", config.id));
                        }
                    };
                    if let Err(err) = super::super::update_provider::write_page_cache(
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
