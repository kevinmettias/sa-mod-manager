use crate::prelude::*;

/// A provider's declared capabilities. The update pipeline and the UI consult
/// this registry instead of hard-coding what each source kind can do, which is
/// the package-lifecycle boundary storefront-style consumers need.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct ProviderDescriptor
{
    pub(crate) kind: &'static str,
    pub(crate) display: &'static str,
    /// The provider can resolve a direct download URL for an update.
    pub(crate) direct_download: bool,
    /// The provider requires a credential (Credential Manager or environment).
    pub(crate) requires_credential: bool,
    /// The provider uses ETag/Last-Modified conditional requests.
    pub(crate) conditional_get: bool,
    pub(crate) notes: &'static str,
}

const PROVIDERS: &[ProviderDescriptor] = &[
    ProviderDescriptor {
        kind: "manual",
        display: "Manual version",
        direct_download: false,
        requires_credential: false,
        conditional_get: false,
        notes: "User-entered latest version; the archive is supplied locally.",
    },
    ProviderDescriptor {
        kind: "github",
        display: "GitHub releases",
        direct_download: true,
        requires_credential: false,
        conditional_get: false,
        notes: "Release list filtered by tag; asset chosen by pattern.",
    },
    ProviderDescriptor {
        kind: "nexus",
        display: "Nexus Mods",
        direct_download: true,
        requires_credential: true,
        conditional_get: false,
        notes: "API v1 with a Credential Manager key; direct links need Premium.",
    },
    ProviderDescriptor {
        kind: "page",
        display: "Mod page version",
        direct_download: false,
        requires_credential: false,
        conditional_get: true,
        notes: "HTTPS page scan with a version pattern; confidence is marked low.",
    },
];

pub(crate) fn provider_descriptors() -> &'static [ProviderDescriptor]
{
    return PROVIDERS;
}

pub(crate) fn provider_descriptor(kind: &str) -> Option<&'static ProviderDescriptor>
{
    let kind = kind.trim().to_ascii_lowercase();
    return PROVIDERS.iter().find(|provider| provider.kind == kind);
}
use sha2::{Digest, Sha256};
use std::io::{Read, Write};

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
    fn is_allowed(self) -> bool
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
/// archive (another game's build) would pass its own hash check. Without a
/// pattern a zip, 7z or rar archive is preferred over source archives.
pub(crate) fn select_github_asset<'a>(
    release: &'a GitHubRelease,
    pattern: Option<&str>,
) -> Option<&'a GitHubAsset>
{
    if let Some(pattern) = pattern.map(str::trim).filter(|pattern| !pattern.is_empty())
    {
        let pattern = pattern.to_ascii_lowercase();
        return release
            .assets
            .iter()
            .find(|asset| asset.name.to_ascii_lowercase().contains(&pattern));
    }
    for extension in [".zip", ".7z", ".rar"]
    {
        if let Some(asset) = release
            .assets
            .iter()
            .find(|asset| asset.name.to_ascii_lowercase().ends_with(extension))
        {
            return Some(asset);
        }
    }
    return release.assets.first();
}

pub(crate) fn parse_nexus_mod_metadata(value: &serde_json::Value) -> NexusModMetadata
{
    return NexusModMetadata {
        mod_id: value
            .get("mod_id")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0),
        name: string_field(value, "name"),
        author: string_field(value, "author"),
        version: string_field(value, "version"),
        summary: string_field(value, "summary"),
        description: string_field(value, "description"),
        picture_url: string_field(value, "picture_url"),
    };
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct NexusFile
{
    pub(crate) file_id: u64,
    pub(crate) name: String,
    pub(crate) version: Option<String>,
    pub(crate) size: Option<u64>,
    pub(crate) category_id: Option<u64>,
    pub(crate) category_name: Option<String>,
    pub(crate) is_primary: bool,
    pub(crate) uploaded_time: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct NexusRelease
{
    pub(crate) version: String,
    pub(crate) name: Option<String>,
    pub(crate) page_url: String,
    pub(crate) file: Option<NexusFile>,
    pub(crate) download_url: Option<String>,
    /// True when Nexus requires the user to open the page (free account, no
    /// premium download link).
    pub(crate) manual: bool,
}

/// Presentation fields from the same Nexus mod document the update check uses.
/// Optional fields are absent for moderated or incomplete mod pages.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct NexusModMetadata
{
    pub(crate) mod_id: u64,
    pub(crate) name: Option<String>,
    pub(crate) author: Option<String>,
    pub(crate) version: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) picture_url: Option<String>,
}

pub(crate) fn fetch_nexus_mod_metadata(
    domain: &str,
    mod_id: u64,
    api_key: &str,
) -> Result<NexusModMetadata, AppError>
{
    if api_key.trim().is_empty()
    {
        return Err(AppError::Usage("a Nexus API key is required".to_string()));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(NEXUS_CONNECT_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(NEXUS_REQUEST_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let url = format!("https://api.nexusmods.com/v1/games/{domain}/mods/{mod_id}.json");
    let nexus_get_json_value = nexus_get_json(
        &agent, &url, api_key,
    );
    return Ok(parse_nexus_mod_metadata(&nexus_get_json_value?));
}

pub(crate) fn parse_nexus_mod(
    value: &serde_json::Value,
) -> Result<(String, Option<String>), AppError>
{
    let version = string_field(value, "version")
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
        .ok_or_else(|| AppError::Usage("Nexus mod response has no version".to_string()))?;
    return Ok((version, string_field(value, "name")));
}

pub(crate) fn parse_nexus_files(value: &serde_json::Value) -> Vec<NexusFile>
{
    let files = value
        .get("files")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    return files
        .iter()
        .filter_map(|file| {
            let file_id = file.get("file_id").and_then(serde_json::Value::as_u64)?;
            Some(NexusFile {
                file_id,
                name: string_field(file, "file_name")?,
                version: string_field(file, "version"),
                size: file
                    .get("size_kb")
                    .and_then(serde_json::Value::as_u64)
                    .map(|kb| kb.saturating_mul(BYTES_PER_KIB)),
                category_id: file
                    .get("category_id")
                    .and_then(serde_json::Value::as_u64),
                category_name: string_field(file, "category_name"),
                is_primary: file
                    .get("is_primary")
                    .and_then(serde_json::Value::as_bool)
                    .unwrap_or(false),
                uploaded_time: string_field(file, "uploaded_time"),
            })
        })
        .collect();
}

fn github_get_json(owner: &str, repo: &str, suffix: &str) -> Result<serde_json::Value, AppError>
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

fn string_field(value: &serde_json::Value, key: &str) -> Option<String>
{
    return value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}
