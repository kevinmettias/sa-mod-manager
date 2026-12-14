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

/// Drop a mod's cached update result and rewrite the summary index, so no
/// badge or panel reports a result for a version the mod no longer has.
pub(crate) fn forget_update_cache(game_root: &Path, mod_id: &str)
{
    forget_cached_result(game_root, mod_id);
    write_cache_index(game_root);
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
fn check_updates_internal(
    game_root: &Path,
    only: Option<&str>,
    members: Option<&BTreeSet<String>>,
) -> Result<UpdateCheckReport, AppError>
{
    ensure_state(game_root)?;
    let checked_unix = unix_now();
    let mods_root = state_directory(game_root).join("mods");
    let mut configs: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&mods_root)
    {
        for entry in entries.flatten()
        {
            let path = entry.path().join("mod.json");
            if path.is_file()
            {
                configs.push((entry.file_name().to_string_lossy().to_string(), path));
            }
        }
    }
    configs.sort_by(|left, right| left.0.cmp(&right.0));

    let mut report = UpdateCheckReport {
        version: 1,
        checked_unix,
        items: Vec::new(),
        skipped: Vec::new(),
        errors: Vec::new(),
    };
    let mut found_requested = only.is_none();
    for (dir_id, path) in configs
    {
        let config = match read_mod_config_json(&path)
        {
            Ok(config) => config,
            Err(err) => {
                report.errors.push(format!("{dir_id}: {err}"));
                continue;
            }
        };
        if let Some(only) = only
            && config.id != only
            && dir_id != only
        {
            continue;
        }
        if let Some(members) = members
            && !members.contains(&config.id)
        {
            continue;
        }
        found_requested = true;
        if let Some(policy) = config.update_policy.as_ref()
        {
            if !policy.include_dependencies
            {
                log_debug!(
                    "update checks for {} exclude dependencies by policy",
                    config.id
                );
            }
            if policy.allow_prerelease
            {
                log_debug!(
                    "update checks for {} allow prereleases by policy",
                    config.id
                );
            }
            if policy.mode.eq_ignore_ascii_case("pinned") || policy.mode.eq_ignore_ascii_case("ignored")
            {
                report
                    .skipped
                    .push(format!("{}: updates are pinned/ignored", config.id));
                forget_cached_result(game_root, &config.id);
                continue;
            }
        }
        let Some(source) = config.update_source.as_ref() else {
            report
                .skipped
                .push(format!("{}: no update source", config.id));
            forget_cached_result(game_root, &config.id);
            continue;
        };
        if !source.confirmed
        {
            report
                .skipped
                .push(format!("{}: update source not confirmed", config.id));
            forget_cached_result(game_root, &config.id);
            continue;
        }
        if super::update_provider::provider_descriptor(&source.kind).is_none()
        {
            report.skipped.push(format!(
                "{}: unsupported update provider `{}`",
                config.id, source.kind
            ));
            continue;
        }
        let mut evidence = source.evidence.clone();
        let mut confidence = source.confidence;
        let lookup = match source.kind.to_ascii_lowercase().as_str()
        {
            "manual" => resolve_manual_source(&config, source),
            "github" => resolve_github_source(&config, source),
            "nexus" => resolve_nexus_source(&config, source, game_root),
            "page" => resolve_page_source(&config, source, game_root),
            other =>
            {
report.skipped.push(format!(
                        "{}: provider `{other}` is not enabled yet",
                        config.id
                    ));
                    continue;
            }
        };
        let resolution = match lookup
        {
            SourceLookup::Resolved(resolution) => resolution,
            SourceLookup::Skipped(note) =>
            {
                report.skipped.push(note);
                continue;
            }
            SourceLookup::Failed(note) =>
            {
                report.errors.push(note);
                continue;
            }
        };
        if let Some(page_evidence) = resolution.evidence
        {
            evidence = Some(page_evidence);
        }
        if let Some(page_confidence) = resolution.confidence
        {
            confidence = Some(page_confidence);
        }
        let latest = resolution.latest;
        let page_url = resolution.page_url;
        let download_url = resolution.download.url;
        let download_name = resolution.download.name;
        let download_sha256 = resolution.download.sha256;
        let download_size = resolution.download.size;
        let latest = latest.as_str();
        let installed = installed_release_version(&config);
        let current = installed.as_deref();
        let scheme = current
            .map(|current| scheme_label(&config, current, latest))
            .unwrap_or_else(|| "unknown".to_string());
        let relation = current
            .map(|current| version_relation(parse_scheme(&scheme), current, latest))
            .unwrap_or(VersionRelation::Unknown);
        let item = UpdateCheckItem {
            mod_id: config.id.clone(),
            current_version: current.map(str::to_string),
            latest_version: latest.to_string(),
            scheme: scheme.clone(),
            relation: relation_label(relation).to_string(),
            status: status_label(current, relation).to_string(),
            source_kind: source.kind.clone(),
            page_url,
            download: DownloadInfo {
                url: download_url,
                name: download_name,
                sha256: download_sha256,
                size: download_size,
            },
            evidence,
            confidence,
            checked_unix,
        };
        write_cache(game_root, &item);
        report.items.push(item);
    }
    if let Some(only) = only
        && !found_requested
    {
        return Err(AppError::Usage(format!("no imported mod `{only}`")));
    }
    write_cache_index(game_root);
    return Ok(report);
}

#[derive(Deserialize)]
struct UpdateCacheFile
{
    item: UpdateCheckItem,
}

#[derive(Deserialize)]
struct UpdateIndexFile
{
    #[serde(default)]
    version: u32,
    #[serde(default)]
    items: BTreeMap<String, UpdateCheckItem>,
}

/// Summarize the last complete check in one file so the UI can load all badges
/// with a single read. The per-mod cache files remain authoritative and are
/// still written for incremental checks.
fn write_cache_index(game_root: &Path)
{
    let cache = read_update_cache_from_files(game_root);
    let body = serde_json::json!({
        "version": 1,
        "generated_unix": unix_now(),
        "items": cache,
    });
    let Ok(text) = serde_json::to_string_pretty(&body) else {
        return;
    };
    let path = cache_index_path(game_root);
    if let Some(parent) = path.parent()
        && let Err(err) = fs::create_dir_all(parent)
    {
        log_warn!("could not create the update index directory: {err}");
        return;
    }
    if let Err(err) = write_text_atomic(&path, &format!("{text}\n"))
    {
        log_warn!("could not write the update index: {err}");
    }
}

/// Read the last `update check` results for every mod. A missing or malformed
/// cache file is skipped; the UI simply shows no badge for that mod.
pub(crate) fn read_update_cache(
    game_root: &Path,
) -> BTreeMap<String, UpdateCheckItem>
{
    // The index written at the end of the last check is the fast path; the
    // per-mod files are the fallback (and what incremental checks update).
    let mut items = match read_capped(&cache_index_path(game_root), MAX_CONTROL_FILE_BYTES)
        .ok()
        .and_then(|text| serde_json::from_str::<UpdateIndexFile>(&text).ok())
        .filter(|index| index.version == 1)
    {
        Some(index) => index.items,
        None => read_update_cache_from_files(game_root),
    };
    // A result names the installed version it compared. Once the mod is at
    // another version (an earlier one restored, a newer one imported, a
    // profile bundle restored) or gone, the result describes nothing
    // installed. Checking here holds for every writer, instead of each one
    // having to remember to drop the cache.
    items.retain(|_, item| is_cached_result_current(game_root, item));
    return items;
}

/// Whether a cached result still describes the mod as installed.
fn is_cached_result_current(game_root: &Path, item: &UpdateCheckItem) -> bool
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(&item.mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return false;
    };
    return installed_release_version(&config) == recorded_version(item.current_version.as_deref());
}

/// A recorded version as update checks compare it: trimmed, absent when blank.
pub(crate) fn recorded_version(version: Option<&str>) -> Option<String>
{
    return version
        .map(str::trim)
        .filter(|version| !version.is_empty())
        .map(str::to_string);
}

/// The version a mod's update checks start from: its recorded release.
pub(crate) fn installed_release_version(config: &ModConfigJson) -> Option<String>
{
    return recorded_version(config.release_version.as_deref());
}

/// Installed providers this mod declares it requires, from its own `requires`
/// list and package metadata. Used for the dependency-update badge.
pub(crate) fn required_dependency_ids(
    config: &ModConfigJson,
) -> std::collections::BTreeSet<String>
{
    let mut ids = std::collections::BTreeSet::new();
    for id in &config.requires
    {
        ids.insert(id.clone());
    }
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            if crate::parsing::has_requirement_declaration(&metadata.format, dependency)
            {
                ids.insert(dependency.id.clone());
            }
        }
    }
    return ids;
}

fn cache_index_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("update")
        .join("index.json");
}

fn read_update_cache_from_files(
    game_root: &Path,
) -> BTreeMap<String, UpdateCheckItem>
{
    let directory = state_directory(game_root)
        .join("update")
        .join("cache");
    let mut cache = BTreeMap::new();
    let Ok(entries) = fs::read_dir(&directory) else {
        return cache;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json")
        {
            continue;
        }
        let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
            continue;
        };
        let Ok(file) = serde_json::from_str::<UpdateCacheFile>(&text) else {
            continue;
        };
        cache.insert(file.item.mod_id.clone(), file.item);
    }
    return cache;
}
#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_confirmed_manual_source_reports_an_update()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].status, "update-available");
        assert_eq!(report.items[0].relation, "newer");
        assert_eq!(report.items[0].scheme, "numeric");
        assert!(state_directory(&root)
            .join("update")
            .join("cache")
            .join("m.json")
            .is_file());
        let cache = read_update_cache(&root);
        assert_eq!(
            cache.get("m").map(|item| item.status.as_str()),
            Some("update-available")
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_cached_result_is_not_shown_once_the_mod_is_at_another_version()
    {
        // A cached result names the version it compared. Every writer that
        // changes a mod's version had to remember to drop it, and restoring
        // an earlier version, re-importing a newer one or restoring a profile
        // bundle did not: the badge and `update status` kept offering an
        // update from a version the mod no longer had, or called a rolled-back
        // mod up to date.
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        check_updates(&root).fixture("check");
        assert_eq!(
            read_update_cache(&root).get("m").map(|item| item.status.clone()).as_deref(),
            Some("update-available")
        );
        std::fs::write(
            state_directory(&root).join("mods").join("m").join("mod.json"),
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.3","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        )
        .fixture("the mod is now at 1.3");

        let cached = read_update_cache(&root);
        assert!(
            !cached.contains_key("m"),
            "no result for a version the mod no longer has: {:?}",
            cached.get("m").map(|item| (&item.current_version, &item.status))
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pinning_a_mod_clears_its_earlier_update_result()
    {
        // A pinned or ignored mod is skipped by every check, which left its
        // last result cached: the badge and panel kept saying an update was
        // available forever after the owner pinned it.
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        check_updates(&root).fixture("first check");
        assert!(read_update_cache(&root).contains_key("m"));
        std::fs::write(
            state_directory(&root).join("mods").join("m").join("mod.json"),
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true},"update_policy":{"mode":"pinned"}}"#,
        )
        .fixture("pin the mod");

        check_updates(&root).fixture("check again");

        assert!(
            !read_update_cache(&root).contains_key("m"),
            "a pinned mod has no update result: {:?}",
            read_update_cache(&root).get("m").map(|item| &item.status)
        );
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn versionless_mods_are_needs_version_not_an_update()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert_eq!(report.items[0].status, "needs-version");
        assert_eq!(report.items[0].relation, "unknown");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_filter_checks_only_that_mod()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"release_version":"1.2","update_source":{"kind":"manual","manual_latest_version":"1.3","confirmed":true}}"#,
        );
        let other = state_directory(&root).join("mods").join("n");
        std::fs::create_dir_all(&other).fixture("create other");
        std::fs::write(
            other.join("mod.json"),
            r#"{"version":1,"id":"n","package":"y","enabled":true,"install_roots":[],"release_version":"2.0","update_source":{"kind":"manual","manual_latest_version":"2.1","confirmed":true}}"#,
        )
        .fixture("write other");
        let report = check_updates_matching(&root, Some("n")).fixture("check");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].mod_id, "n");
        assert!(report.skipped.is_empty());
        assert!(check_updates_matching(&root, Some("missing")).is_err());

        // Profile scope keeps only the profile's members.
        let members: BTreeSet<String> = ["m".to_string()].into_iter().collect();
        let scoped = check_updates_internal(&root, None, Some(&members)).fixture("scoped");
        assert_eq!(scoped.items.len(), 1);
        assert_eq!(scoped.items[0].mod_id, "m");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unconfirmed_and_missing_sources_are_skipped()
    {
        let root = test_fixture(
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"update_source":{"kind":"manual","manual_latest_version":"1.3"}}"#,
        );
        let report = check_updates(&root).fixture("check");
        assert!(report.items.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert!(report.skipped[0].contains("not confirmed"));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn the_index_is_the_fast_path_for_reading_the_cache()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-index-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = cache_index_path(&root);
        fs::create_dir_all(path.parent().fixture("index parent")).fixture("index dir");
        // The cached result describes the mod as installed, at 1.0.
        let config = state_directory(&root).join("mods").join("m").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&config, r#"{"version":1,"id":"m","package":"x","install_roots":[],"release_version":"1.0"}"#)
            .fixture("write config");
        let body = serde_json::json!({
            "version": 1,
            "generated_unix": 1,
            "items": {
                "m": {
                    "mod_id": "m",
                    "current_version": "1.0",
                    "latest_version": "2.0",
                    "scheme": "numeric",
                    "relation": "newer",
                    "status": "update-available",
                    "source_kind": "manual",
                    "page_url": null,
                    "download_url": null,
                    "download_name": null,
                    "download_sha256": null,
                    "download_size": null,
                    "evidence": null,
                    "confidence": null,
                    "checked_unix": SAMPLE_CHECKED_UNIX
                }
            }
        });
        fs::write(&path, serde_json::to_string(&body).fixture("index")).fixture("write index");
        let cache = read_update_cache(&root);
        assert_eq!(cache.len(), 1);
        assert_eq!(cache["m"].latest_version, "2.0"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

        // A malformed index falls back to the per-mod files (none here).
        fs::write(&path, "{not json").fixture("break index");
        assert!(read_update_cache(&root).is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn test_fixture(config: &str) -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-check-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let dir = state_directory(&root).join("mods").join("m");
        std::fs::create_dir_all(&dir).fixture("create fixture");
        std::fs::write(dir.join("mod.json"), config).fixture("write config");
        return root;
    }
}
