//! GitHub releases provider: release and asset parsing, tag and asset selection, and the API fetch.

use super::{Serialize, AppError};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GitHubAsset
{
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) size: Option<u64>,
    pub(crate) sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GitHubRelease
{
    pub(crate) tag: String,
    pub(crate) name: Option<String>,
    pub(crate) page_url: Option<String>,
    pub(crate) prerelease: bool,
    pub(crate) assets: Vec<GitHubAsset>,
}

/// Parse the GitHub release payload. Kept pure so the provider can be tested
/// from fixtures without network access.
pub(crate) fn parse_github_release(
    value: &serde_json::Value,
) -> Result<GitHubRelease, AppError>
{
    let tag = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .ok_or_else(|| AppError::Usage("GitHub release has no tag_name".to_string()))?
        .to_string();
    let name = value
        .get("name")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let page_url = value
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let assets = value
        .get("assets")
        .and_then(serde_json::Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|asset| {
                    let name = asset
                        .get("name")
                        .and_then(serde_json::Value::as_str)?
                        .to_string();
                    let url = asset
                        .get("browser_download_url")
                        .and_then(serde_json::Value::as_str)?
                        .to_string();
                    let size = asset
                        .get("size")
                        .and_then(serde_json::Value::as_u64);
                    let sha256 = asset
                        .get("digest")
                        .and_then(serde_json::Value::as_str)
                        .and_then(|digest| digest.strip_prefix("sha256:"))
                        .map(str::to_string);
                    Some(GitHubAsset {
                        name,
                        url,
                        size,
                        sha256,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    return Ok(GitHubRelease {
        tag,
        name,
        page_url,
        prerelease: value
            .get("prerelease")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        assets,
    });
}

/// Fetch the latest GitHub release for `owner/repo`. HTTPS only; a status error
/// is reported with the code so a missing repo or rate limit is diagnosable.
pub(crate) fn fetch_github_release(
    owner: &str,
    repo: &str,
) -> Result<GitHubRelease, AppError>
{
    let github_get_json_value_2 = github_get_json(owner, repo, "releases/latest");
    return parse_github_release(&github_get_json_value_2?);
}

/// Parse the releases list endpoint, skipping any entry without a tag.
pub(crate) fn parse_github_releases(value: &serde_json::Value) -> Vec<GitHubRelease>
{
    return value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| parse_github_release(item).ok())
                .collect()
        })
        .unwrap_or_default();
}

/// Pick the newest release whose tag contains `tag_pattern` (case-insensitive).
/// GitHub returns releases newest first, so the first match wins.
pub(crate) fn select_github_release<'a>(
    releases: &'a [GitHubRelease],
    tag_pattern: Option<&str>,
    prerelease: PrereleaseAllowance,
) -> Option<&'a GitHubRelease>
{
    let pattern = tag_pattern
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .map(str::to_ascii_lowercase);
    return releases.iter().find(|release| {
        if release.prerelease && !prerelease.is_allowed()
        {
            return false;
        }
        match &pattern
        {
            Some(pattern) => release.tag.to_ascii_lowercase().contains(pattern),
            None => true,
        }
    });
}

/// Whether prerelease GitHub versions may satisfy a release match.
#[derive(Clone, Copy)]
pub(crate) enum PrereleaseAllowance
{
    Allow,
    StableOnly,
}

impl PrereleaseAllowance
{
    pub(super) fn is_allowed(self) -> bool
    {
        return matches!(self, PrereleaseAllowance::Allow);
    }
}

pub(crate) fn fetch_github_release_matching(
    owner: &str,
    repo: &str,
    tag_pattern: Option<&str>,
    prerelease: PrereleaseAllowance,
) -> Result<GitHubRelease, AppError>
{
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if tag_pattern
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .is_none()
        && !prerelease.is_allowed()
    {
        return fetch_github_release(owner, repo);
    }
    let github_get_json_value = github_get_json(owner, repo, "releases?per_page=30");
    let releases = parse_github_releases(&github_get_json_value?);
    return select_github_release(&releases, tag_pattern, prerelease)
        .cloned()
        .ok_or_else(|| {
            AppError::Usage(match tag_pattern
            {
                Some(pattern) => format!(
                    "no GitHub release tag of {owner}/{repo} contains `{pattern}`"
                ),
                None => format!(
                    "{owner}/{repo} has no non-prerelease release; allow prereleases to use one"
                ),
            })
        });
}

/// Pick the release asset to download. An explicit pattern decides alone: a
/// release with no asset it matches has none to download, since another
/// archive (another game's build) would pass its own hash check. More than
/// one matching asset is an ambiguity error, never a first-asset choice.
/// Without a pattern a zip, 7z or rar archive is preferred over source
/// archives; multiple preferred archives are also an ambiguity error.
// multi-match-resolution: github release asset selection
pub(crate) fn select_github_asset<'a>(
    release: &'a GitHubRelease,
    pattern: Option<&str>,
) -> Result<Option<&'a GitHubAsset>, String>
{
    if let Some(pattern) = pattern.map(str::trim).filter(|pattern| !pattern.is_empty())
    {
        let pattern = pattern.to_ascii_lowercase();
        let matches: Vec<&GitHubAsset> = release
            .assets
            .iter()
            .filter(|asset| return asset.name.to_ascii_lowercase().contains(&pattern))
            .collect();
        if matches.len() > 1
        {
            let names: Vec<&str> = matches.iter().map(|asset| return asset.name.as_str()).collect();
            return Err(format!(
                "asset pattern `{pattern}` matches more than one release asset ({}); use a more specific pattern",
                names.join(", ")
            ));
        }
        return Ok(matches.into_iter().next());
    }
    for extension in [".zip", ".7z", ".rar"]
    {
        let matches: Vec<&GitHubAsset> = release
            .assets
            .iter()
            .filter(|asset| return asset.name.to_ascii_lowercase().ends_with(extension))
            .collect();
        if matches.len() > 1
        {
            let names: Vec<&str> = matches.iter().map(|asset| return asset.name.as_str()).collect();
            return Err(format!(
                "release {} has more than one {extension} asset ({}); set an asset pattern",
                release.tag,
                names.join(", ")
            ));
        }
        if let Some(asset) = matches.into_iter().next()
        {
            return Ok(Some(asset));
        }
    }
    return Ok(release.assets.first());
}

pub(super) fn github_get_json(owner: &str, repo: &str, suffix: &str) -> Result<serde_json::Value, AppError>
{
    let url = format!("https://api.github.com/repos/{owner}/{repo}/{suffix}");
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(GITHUB_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(GITHUB_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, response) => {
            let limit = response
                .header("X-RateLimit-Remaining")
                .filter(|remaining| *remaining == "0")
                .and_then(|_| response.header("X-RateLimit-Reset"))
                .map(|reset| format!(" (rate limited until unix {reset})"))
                .unwrap_or_default();
            AppError::Usage(format!(
                "GitHub API returned {code} for {owner}/{repo}{limit}"
            ))
        }
            ureq::Error::Transport(transport) => {
                AppError::Tool(format!("GitHub request failed: {transport}"))
            }
        })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "GitHub response redirected away from HTTPS".to_string(),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("GitHub response could not be read: {err}")))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("GitHub response is not JSON: {err}")));
}

/// Never sleep longer than this during a check; a longer rate-limit window is
/// reported instead so the user can retry later.
/// HTTP timeouts: GitHub accepts a slow metadata call; Nexus checks are
/// bounded tighter so a health check cannot stall the UI.
pub(super) const GITHUB_TIMEOUT_SECS: u64 = 30;
