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

/// Prefer the MAIN-category file, the primary one when several exist, then the
/// newest upload; fall back to the first file when categories are absent.
pub(crate) fn select_nexus_main_file(files: &[NexusFile]) -> Option<&NexusFile>
{
    let main: Vec<&NexusFile> = files
        .iter()
        .filter(|file| {
            file.category_id == Some(1)
                || file
                    .category_name
                    .as_deref()
                    .map(|name| name.eq_ignore_ascii_case("MAIN"))
                    .unwrap_or(false)
        })
        .collect();
    if main.is_empty()
    {
        return files.first();
    }
    if let Some(primary) = main.iter().find(|file| file.is_primary)
    {
        return Some(*primary);
    }
    return main
        .iter()
        .max_by_key(|file| file.uploaded_time.clone())
        .copied();
}

pub(crate) fn parse_nexus_download_link(value: &serde_json::Value) -> Option<String>
{
    let first = value.as_array()?.first()?;
    let uri = first
        .get("URI")
        .or_else(|| first.get("uri"))
        .and_then(serde_json::Value::as_str)?;
    if !uri.starts_with("https://")
    {
        return None;
    }
    return Some(uri.to_string());
}

const NEXUS_MAX_ATTEMPTS: u32 = 3;
/// Never sleep longer than this during a check; a longer rate-limit window is
/// reported instead so the user can retry later.
/// HTTP timeouts: GitHub accepts a slow metadata call; Nexus checks are
/// bounded tighter so a health check cannot stall the UI.
const GITHUB_TIMEOUT_SECS: u64 = 30;
const NEXUS_CONNECT_TIMEOUT_SECS: u64 = 10;
const NEXUS_REQUEST_TIMEOUT_SECS: u64 = 20;
const NEXUS_METADATA_CONNECT_TIMEOUT_SECS: u64 = 30;
const NEXUS_METADATA_TIMEOUT_SECS: u64 = 60;
const DOWNLOAD_CONNECT_TIMEOUT_SECS: u64 = 30;
const DOWNLOAD_TIMEOUT_SECS: u64 = 600;
/// A rate-limited call backs off by `1 << shift`, capped at this shift.
const BACKOFF_MAX_SHIFT: u32 = 4;
const HTTP_TOO_MANY_REQUESTS: u16 = 429;
const HTTP_NOT_MODIFIED: u16 = 304;
const BYTES_PER_KIB: u64 = 1024;
const API_KEY_MAX_BYTES: usize = 40;
const SNIPPET_BEFORE_BYTES: usize = 60;
const SNIPPET_AFTER_BYTES: usize = 20;
const SNIPPET_MAX_CHARS: usize = 160;
const ASSET_SAMPLE_LIMIT: usize = 16;
const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;
const PROGRESS_REPORT_BYTES: u64 = 256 * 1024;
const NEXUS_MAX_BACKOFF_SECS: u64 = 30;

pub(crate) fn fetch_nexus_release(
    domain: &str,
    mod_id: u64,
    api_key: &str,
) -> Result<NexusRelease, AppError>
{
    if api_key.trim().is_empty()
    {
        return Err(AppError::Usage("a Nexus API key is required".to_string()));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(NEXUS_METADATA_CONNECT_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(NEXUS_METADATA_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let mod_url = format!("https://api.nexusmods.com/v1/games/{domain}/mods/{mod_id}.json");
    let nexus_get_json_value_2 = nexus_get_json(&agent, &mod_url, api_key);
    let (version, name) = parse_nexus_mod(&nexus_get_json_value_2?)?;
    let files_url = format!(
        "https://api.nexusmods.com/v1/games/{domain}/mods/{mod_id}/files.json"
    );
    let nexus_get_json_value = nexus_get_json(&agent, &files_url, api_key);
    let files = parse_nexus_files(&nexus_get_json_value?);
    let file = select_nexus_main_file(&files).cloned();
    let mut download_url = None;
    let mut manual = file.is_none();
    if let Some(file) = &file
    {
        let link_url = format!(
            "https://api.nexusmods.com/v1/games/{domain}/mods/{mod_id}/files/{}/download_link.json",
            file.file_id
        );
        match nexus_get_json(&agent, &link_url, api_key)
        {
            Ok(value) => {
                download_url = parse_nexus_download_link(&value);
                manual = download_url.is_none();
            }
            Err(_) => {
                // Free accounts have no manager download link; the page handoff
                // is the supported route.
                manual = true;
            }
        }
    }
    return Ok(NexusRelease {
        version,
        name,
        page_url: format!("https://www.nexusmods.com/{domain}/mods/{mod_id}"),
        file,
        download_url,
        manual,
    });
}

fn nexus_get_json(
    agent: &ureq::Agent,
    url: &str,
    api_key: &str,
) -> Result<serde_json::Value, AppError>
{
    let response = retry_rate_limited(|| {
        agent
            .get(url)
            .set("apikey", api_key)
            .set("Application-Name", "sa-mod-manager")
            .set("Application-Version", "0.1.0")
            .set("Accept", "application/json")
            .call()
            .map_err(Box::new)
    })
    .map_err(|err| match *err {
        ureq::Error::Status(code, failed) =>
        {
            let retry = failed
                .header("Retry-After")
                .map(|retry| format!(" (retry after {retry}s)"))
                .unwrap_or_default();
            let remaining = failed
                .header("X-RL-Remaining")
                .map(|remaining| format!("; {remaining} requests remaining in the window"))
                .unwrap_or_default();
            AppError::Usage(format!(
                "Nexus API returned {code}{retry}{remaining}"
            ))
        }
        ureq::Error::Transport(transport) =>
        {
            AppError::Tool(format!("Nexus request failed: {transport}"))
        }
    })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "Nexus response redirected away from HTTPS".to_string(),
        ));
    }
    // Throttle the next request when this one exhausted the rate-limit window.
    if response
        .header("X-RL-Remaining")
        .and_then(|value| value.trim().parse::<u64>().ok())
        == Some(0)
        && let Some(reset) = response
            .header("X-RL-Reset")
            .and_then(|value| value.trim().parse::<u64>().ok())
    {
        std::thread::sleep(std::time::Duration::from_secs(
            reset.min(NEXUS_MAX_BACKOFF_SECS),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("Nexus response could not be read: {err}")))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("Nexus response is not JSON: {err}")));
}

/// Run an HTTP call, retrying a 429 up to `NEXUS_MAX_ATTEMPTS` with the
/// rate-limit backoff. Other errors are returned unchanged.
fn retry_rate_limited<Response>(
    mut call: impl FnMut() -> Result<Response, Box<ureq::Error>>,
) -> Result<Response, Box<ureq::Error>>
{
    let mut attempt = 0;
    return loop
    {
        match call()
        {
            Ok(value) => break Ok(value),
            Err(err) =>
            {
                match *err
                {
                    ureq::Error::Status(HTTP_TOO_MANY_REQUESTS, limited)
                        if attempt + 1 < NEXUS_MAX_ATTEMPTS =>
                    {
                        let delay = throttle_backoff_seconds(
                            limited.header("Retry-After"),
                            limited.header("X-RL-Reset"),
                            attempt,
                        );
                        std::thread::sleep(std::time::Duration::from_secs(delay));
                        attempt += 1;
                    }
                    other => return Err(Box::new(other)),
                }
            }
        }
    };
}

/// The wait before retrying a rate-limited request: `Retry-After` wins, then
/// `X-RL-Reset` (seconds), then exponential 1/2/4s, capped.
fn throttle_backoff_seconds(
    retry_after: Option<&str>,
    rate_limit_reset: Option<&str>,
    attempt: u32,
) -> u64
{
    let parse = |value: Option<&str>| {
        value
            .map(str::trim)
            .and_then(|value| value.parse::<u64>().ok())
    };
    return parse(retry_after)
        .or_else(|| parse(rate_limit_reset))
        .unwrap_or(1u64 << attempt.min(BACKOFF_MAX_SHIFT))
        .min(NEXUS_MAX_BACKOFF_SECS); // literal: allow backoff cap is a local tuning constant
}

/// A version found by scanning a mod's page, plus the conditional-GET state
/// needed to avoid re-downloading an unchanged page.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct PageVersion
{
    pub(crate) version: String,
    pub(crate) evidence: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) etag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) last_modified: Option<String>,
}

/// Read the first plausible version after a label. With a pattern, the first
/// occurrence of the pattern wins; without one, the first occurrence of the
/// word "version" wins. Conservative by design: a page with no version token
/// reports none rather than guessing.
pub(crate) fn extract_page_version(
    text: &str,
    pattern: Option<&str>,
) -> Option<(String, String)>
{
    let lower = text.to_ascii_lowercase();
    if let Some(pattern) = pattern.map(str::trim).filter(|pattern| !pattern.is_empty())
    {
        let marker = pattern.to_ascii_lowercase();
        let mut search = 0;
        while let Some(found) = lower[search..].find(&marker)
        {
            let value_start = search + found + marker.len();
            if let Some((end, token)) = read_version_token(text, value_start)
            {
                return Some((token, page_evidence(text, value_start, end)));
            }
            search = value_start;
            if search >= lower.len()
            {
                break;
            }
        }
        return None;
    }
    let mut search = 0;
    while let Some(found) = lower[search..].find("version")
    {
        let label_start = search + found;
        let value_start = label_start + "version".len();
        if let Some((end, token)) = read_version_token(text, value_start)
        {
            if let Some(tag) = containing_tag_name(text, label_start)
                && is_markup_noise_tag(&tag)
            {
                search = value_start;
                continue;
            }
            return Some((token, page_evidence(text, value_start, end)));
        }
        search = value_start;
        if search >= lower.len()
        {
            break;
        }
    }
    return None;
}

fn read_version_token(text: &str, start: usize) -> Option<(usize, String)>
{
    let mut index = start;
    while index < text.len()
    {
        let ch = text[index..].chars().next()?;
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if ch.is_ascii_digit() || ch == 'v' || ch == 'V'
        {
            break;
        }
        if !(ch.is_whitespace()
            || matches!(ch, '"' | '\'' | ':' | '=' | '>' | '(' | '[' | '|' | '-' | '_'))
        {
            return None;
        }
        index += ch.len_utf8();
    }
    let mut end = index;
    while end < text.len()
    {
        let ch = text[end..].chars().next()?;
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | '+')
        {
            end += ch.len_utf8();
        }
        else
        {
            break;
        }
    }
    if end <= index
    {
        return None;
    }
    let token = text[index..end]
        .trim_end_matches(['.', '-', '_', '+'])
        .to_string();
    if token.is_empty() || token.len() > API_KEY_MAX_BYTES
    {
        return None;
    }
    if !token.chars().any(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let first = token.as_bytes().first().copied()?;
    let starts_like_a_version = first.is_ascii_digit()
        || ((first == b'v' || first == b'V')
            && token
                .as_bytes()
                .get(1)
                .map(|next| next.is_ascii_digit())
                .unwrap_or(false));
    if !starts_like_a_version
    {
        return None;
    }
    return Some((end, token));
}

fn page_evidence(text: &str, start: usize, end: usize) -> String
{
    let mut from = start.saturating_sub(SNIPPET_BEFORE_BYTES);
    while from > 0 && !text.is_char_boundary(from)
    {
        from -= 1;
    }
    let mut to = (end + SNIPPET_AFTER_BYTES).min(text.len());
    while to < text.len() && !text.is_char_boundary(to)
    {
        to += 1;
    }
    let snippet = text[from..to].split_whitespace().collect::<Vec<_>>().join(" ");
    let mut snippet = snippet.chars().take(SNIPPET_MAX_CHARS).collect::<String>();
    if to < text.len()
    {
        snippet.push_str(" ...");
    }
    return snippet;
}

/// The name of the markup tag a position sits inside, when it is inside an
/// unterminated tag. Used to ignore SVG `version="1.1"` attributes, which are
/// the drawing format rather than the mod's release.
fn containing_tag_name(text: &str, position: usize) -> Option<String>
{
    let prefix = text.get(..position)?;
    let open = prefix.rfind('<')?;
    if prefix.get(open..)?.contains('>')
    {
        return None;
    }
    let name = prefix
        .get(open + 1..)?
        .trim_start_matches('/')
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ':' | '-'))
        .collect::<String>()
        .to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    return Some(name);
}

fn is_markup_noise_tag(name: &str) -> bool
{
    return matches!(
        name,
        "svg" | "path" | "use" | "symbol" | "defs" | "g" | "mask" | "clippath"
            | "lineargradient" | "radialgradient"
    );
}

/// The cache key includes the scan pattern: changing `--pattern` must not
/// reuse an entry captured with a different rule.
pub(crate) fn page_cache_path(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
) -> PathBuf
{
    let key_source = format!("{url}\n{}", pattern.unwrap_or(""));
    let digest = Sha256::digest(key_source.as_bytes());
    let key = digest
        .iter()
        .take(ASSET_SAMPLE_LIMIT)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    return state_directory(game_root)
        .join("update")
        .join("page-cache")
        .join(format!("{key}.json"));
}

pub(crate) fn read_page_cache(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
) -> Option<PageVersion>
{
    let path = page_cache_path(game_root, url, pattern);
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES).ok()?;
    let entry = serde_json::from_str::<PageVersion>(&text).ok()?;
    if entry.version.trim().is_empty()
    {
        return None;
    }
    return Some(entry);
}

pub(crate) fn write_page_cache(
    game_root: &Path,
    url: &str,
    pattern: Option<&str>,
    entry: &PageVersion,
) -> Result<(), AppError>
{
    let path = page_cache_path(game_root, url, pattern);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(entry)
        .map_err(|err| AppError::Tool(format!("serialize page cache: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;
/// Fetch a mod page and extract its version. Conditional GET with the cached
/// ETag/Last-Modified avoids re-reading an unchanged page. HTTPS only; the
/// body is bounded before it is scanned.
pub(crate) fn fetch_page_version(
    url: &str,
    pattern: Option<&str>,
    cached: Option<&PageVersion>,
) -> Result<PageVersion, AppError>
{
    if !url.starts_with("https://")
    {
        return Err(AppError::Usage(
            "page update sources must use HTTPS".to_string(),
        ));
    }
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(NEXUS_METADATA_CONNECT_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(NEXUS_METADATA_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = retry_rate_limited(|| {
        let mut request = agent.get(url);
        if let Some(cached) = cached
        {
            if let Some(etag) = cached.etag.as_deref()
            {
                request = request.set("If-None-Match", etag);
            }
            if let Some(last_modified) = cached.last_modified.as_deref()
            {
                request = request.set("If-Modified-Since", last_modified);
            }
        }
        request.call().map_err(Box::new)
    })
    .map_err(|err| match *err {
        ureq::Error::Status(code, response) =>
        {
            let retry = response
                .header("Retry-After")
                .map(|retry| format!(" (retry after {retry}s)"))
                .unwrap_or_default();
            AppError::Usage(format!("page update source returned {code}{retry}"))
        }
        ureq::Error::Transport(transport) =>
        {
            AppError::Tool(format!("page update request failed: {transport}"))
        }
    })?;
    if response.status() == HTTP_NOT_MODIFIED
    {
        let Some(cached) = cached else {
            return Err(AppError::Tool(
                "the page returned 304 but no cached copy exists".to_string(),
            ));
        };
        return Ok(cached.clone());
    }
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "page update source redirected away from HTTPS".to_string(),
        ));
    }
    let etag = response.header("ETag").map(str::to_string);
    let last_modified = response.header("Last-Modified").map(str::to_string);
    let mut reader = response.into_reader().take(MAX_PAGE_BYTES as u64 + 1);
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|err| AppError::Tool(format!("page update response could not be read: {err}")))?;
    if bytes.len() > MAX_PAGE_BYTES
    {
        return Err(AppError::Usage(format!(
            "page update source is over the {MAX_PAGE_BYTES}-byte limit"
        )));
    }
    let text = String::from_utf8_lossy(&bytes);
    let Some((version, evidence)) = extract_page_version(&text, pattern) else {
        return Err(AppError::Usage(match pattern
        {
            Some(pattern) => format!(
                "no version found after `{pattern}` on the page; check --pattern"
            ),
            None => "no version token found on the page; set --pattern".to_string(),
        }));
    };
    return Ok(PageVersion {
        version,
        evidence,
        etag,
        last_modified,
    });
}

/// Download an update asset: HTTPS only, bounded, streamed to a `.part` file
/// and atomically renamed. When the provider published a SHA-256, a mismatch
/// removes the partial file instead of importing unknown bytes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DownloadProgress
{
    pub(crate) received: u64,
    pub(crate) total: Option<u64>,
}

pub(crate) fn download_asset(
    url: &str,
    destination: &Path,
    expected_sha256: Option<&str>,
    max_bytes: u64,
) -> Result<(), AppError>
{
    return download_asset_with_progress(
        DownloadRequest {
            url,
            destination,
            expected_sha256,
            max_bytes,
        },
        &mut |_| {},
    );
}

/// Download with a byte-progress callback. Updates are throttled to 256 KiB so
/// a slow callback cannot dominate a large download.
/// One asset download and its verification budget.
pub(crate) struct DownloadRequest<'a>
{
    pub(crate) url: &'a str,
    pub(crate) destination: &'a Path,
    pub(crate) expected_sha256: Option<&'a str>,
    pub(crate) max_bytes: u64,
}

pub(crate) fn download_asset_with_progress(
    request: DownloadRequest<'_>,
    progress: &mut dyn FnMut(DownloadProgress),
) -> Result<(), AppError>
{
    let DownloadRequest {
        url,
        destination,
        expected_sha256,
        max_bytes,
    } = request;
    if !url.starts_with("https://")
    {
        return Err(AppError::Usage(
            "update downloads must use HTTPS".to_string(),
        ));
    }
    let Some(parent) = destination.parent() else {
        return Err(AppError::Usage(format!(
            "download destination has no parent: {}",
            destination.display()
        )));
    };
    fs::create_dir_all(parent)?;
    let file_name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("update-archive");
    let partial = parent.join(format!("{file_name}.part"));
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(DOWNLOAD_CONNECT_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(DOWNLOAD_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response =
        retry_rate_limited(|| agent.get(url).call().map_err(Box::new)).map_err(|err| match *err {
        ureq::Error::Status(code, failed) =>
        {
            let retry = failed
                .header("Retry-After")
                .map(|retry| format!(" (retry after {retry}s)"))
                .unwrap_or_default();
            AppError::Usage(format!("update download returned {code}{retry}"))
        }
        ureq::Error::Transport(transport) =>
        {
            AppError::Tool(format!("update download failed: {transport}"))
        }
    })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "update download redirected away from HTTPS".to_string(),
        ));
    }
    let content_length = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    if let Some(length) = content_length
        && length > max_bytes
    {
        return Err(AppError::Usage(format!(
            "update download is {length} bytes, over the {max_bytes}-byte limit"
        )));
    }
    let mut reader = response.into_reader();
    let mut file = fs::File::create(&partial)
        .with_context(|| format!("create {}", partial.display()))?;
    let mut hasher = Sha256::new();
    let mut total = 0u64;
    let mut last_reported = 0u64;
    let mut buffer = [0u8; DOWNLOAD_BUFFER_BYTES];
    loop
    {
        let read = reader
            .read(&mut buffer)
            .with_context(|| format!("read {}", url))?;
        if read == 0
        {
            break;
        }
        total += read as u64;
        if total > max_bytes
        {
            let _ = fs::remove_file(&partial);
            return Err(AppError::Usage(format!(
                "update download exceeded the {max_bytes}-byte limit"
            )));
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])
            .with_context(|| format!("write {}", partial.display()))?;
        if total - last_reported >= PROGRESS_REPORT_BYTES
        {
            last_reported = total;
            progress(DownloadProgress {
                received: total,
                total: content_length,
            });
        }
    }
    progress(DownloadProgress {
        received: total,
        total: content_length,
    });
    file.sync_all()?;
    drop(file);
    if let Some(expected) = expected_sha256
    {
        let actual: String = hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let expected = expected
            .trim()
            .strip_prefix("sha256:")
            .unwrap_or(expected)
            .to_ascii_lowercase();
        if expected != actual
        {
            let _ = fs::remove_file(&partial);
            return Err(AppError::Usage(format!(
                "update download hash mismatch (expected {expected}, found {actual})"
            )));
        }
    }
    fs::rename(&partial, destination)
        .with_context(|| format!("rename download into {}", destination.display()))?;
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the provider response under judgment is what these name.
    const SAMPLE_ASSET_SMALL_BYTES: u64 = 10;
    const SAMPLE_ASSET_LARGE_BYTES: u64 = 20;
    const SAMPLE_ASSET_COUNT: usize = 2;
    const SAMPLE_MOD_ID: u64 = 233008;
    const SAMPLE_FILE_COUNT: usize = 3;
    const SAMPLE_OPTIONAL_SIZE_KB: u64 = 10;
    const SAMPLE_MAIN_SIZE_KB: u64 = 20;
    const SAMPLE_NEWER_SIZE_KB: u64 = 30;
    const SAMPLE_SECOND_FILE_ID: u64 = 2;
    const SAMPLE_THIRD_FILE_ID: u64 = 3;
    const SAMPLE_RETRY_AFTER_SECS: u64 = 5;
    const SAMPLE_RESET_ONLY_SECS: u64 = 7;
    const SAMPLE_BACKOFF_ATTEMPT_THREE: u32 = 3;
    const SAMPLE_BACKOFF_SECS_AT_ONE: u64 = 2;
    const SAMPLE_BACKOFF_SECS_AT_THREE: u64 = 8;
    const SAMPLE_NONSENSE_RESET_SECS: u64 = 3;
    const SAMPLE_CHUNK_BYTES: u64 = 1024;
    const SAMPLE_RELEASE_COUNT: usize = 2;

    #[test]
    fn an_asset_pattern_that_matches_nothing_selects_no_asset()
    {
        // A source's asset pattern picks one of a release's archives. When a
        // later release renamed that archive, the pattern matched nothing and
        // the first archive was taken instead: its own hash checked out, so
        // another build (the VC one for an SA source) was imported as the mod.
        let asset = |name: &str| GitHubAsset {
            name: name.to_string(),
            url: format!("https://example.invalid/{name}"),
            size: Some(1),
            sha256: Some("abc".to_string()),
        };
        let release = GitHubRelease {
            tag: "v2.0".to_string(),
            name: None,
            page_url: None,
            prerelease: false,
            assets: vec![asset("Mod-VC.zip"), asset("Mod_SA.zip")],
        };

        assert!(select_github_asset(&release, Some("mod-sa")).is_none());
        assert_eq!(
            select_github_asset(&release, Some("mod_sa")).map(|asset| asset.name.as_str()),
            Some("Mod_SA.zip")
        );
    }

    #[test]
    fn parses_release_and_prefers_an_archive()
    {
        let release = parse_github_release(&release()).fixture("parse");
        assert_eq!(release.tag, "v1.2.3"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(release.page_url.as_deref(), Some("https://github.com/owner/repo/releases/tag/v1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(release.assets.len(), SAMPLE_ASSET_COUNT);
        assert_eq!(release.assets[1].sha256.as_deref(), Some("abc123"));
        let asset = select_github_asset(&release, None).fixture("asset");
        assert_eq!(asset.name, "mod-1.2.3.zip"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        let selected = select_github_asset(&release, Some("source")).fixture("pattern");
        assert_eq!(selected.name, "source.tar.gz");
    }

    fn release() -> serde_json::Value
    {
        return serde_json::json!({
            "tag_name": "v1.2.3",
            "name": "Version 1.2.3",
            "html_url": "https://github.com/owner/repo/releases/tag/v1.2.3",
            "assets": [
                { "name": "source.tar.gz", "browser_download_url": "https://example.invalid/source.tar.gz", "size": SAMPLE_ASSET_SMALL_BYTES },
                { "name": "mod-1.2.3.zip", "browser_download_url": "https://example.invalid/mod.zip", "size": SAMPLE_ASSET_LARGE_BYTES, "digest": "sha256:abc123" }
            ]
        });
    }

    #[test]
    fn parses_nexus_presentation_metadata_and_tolerates_missing_fields()
    {
        let metadata = parse_nexus_mod_metadata(&serde_json::json!({
            "mod_id": SAMPLE_MOD_ID,
            "name": "Prop Vehicles Project",
            "author": "Makar_SmW86",
            "version": "1.4",
            "summary": "Adds abandoned vehicles.",
            "description": "[b]Abandoned cars[/b] around San Andreas.",
            "picture_url": "https://staticdelivery.nexusmods.com/mods/233008.png"
        }));
        assert_eq!(metadata.name.as_deref(), Some("Prop Vehicles Project"));
        assert_eq!(metadata.author.as_deref(), Some("Makar_SmW86"));
        assert_eq!(metadata.version.as_deref(), Some("1.4")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(metadata.picture_url.as_deref(), Some("https://staticdelivery.nexusmods.com/mods/233008.png"));

        // A moderated page can omit name/summary/description/picture.
        let sparse = parse_nexus_mod_metadata(&serde_json::json!({ "mod_id": 1, "version": "1" }));
        assert_eq!(sparse.name, None);
        assert_eq!(sparse.summary, None);
        assert_eq!(sparse.picture_url, None);
    }

    #[test]
    fn parses_nexus_files_and_picks_the_main_file()
    {
        let files = parse_nexus_files(&serde_json::json!({
            "files": [
                { "file_id": 1, "file_name": "old.zip", "category_name": "OPTIONAL", "size_kb": SAMPLE_OPTIONAL_SIZE_KB },
                { "file_id": SAMPLE_SECOND_FILE_ID, "file_name": "main.zip", "category_name": "MAIN", "size_kb": SAMPLE_MAIN_SIZE_KB, "is_primary": true },
                { "file_id": SAMPLE_THIRD_FILE_ID, "file_name": "newer-main.zip", "category_name": "MAIN", "size_kb": SAMPLE_NEWER_SIZE_KB, "uploaded_time": "2026-01-01T00:00:00Z" }
            ]
        }));
        assert_eq!(files.len(), SAMPLE_FILE_COUNT);
        let main = select_nexus_main_file(&files).fixture("main");
        assert_eq!(main.name, "main.zip");
        assert_eq!(main.size, Some(SAMPLE_MAIN_SIZE_KB * BYTES_PER_KIB));
    }


    #[test]
    fn provider_descriptors_cover_every_kind()
    {
        for kind in provider_descriptors_cover_every_kind_cases()
        {
            assert!(provider_descriptor(kind).is_some(), "{kind}");
        }
        assert!(provider_descriptor(" NEXUS ").is_some());
        assert!(provider_descriptor("nope").is_none());
        assert!(provider_descriptor("nexus")
            .fixture("nexus")
            .requires_credential);
        assert!(provider_descriptor("page").fixture("page").conditional_get);
    }


    /// Cases for `provider_descriptors_cover_every_kind`, declared apart from the logic that reads them.
    fn provider_descriptors_cover_every_kind_cases() -> Vec<&'static str>
    {
        return vec!["manual", "github", "nexus", "page"];
    }
    #[test]
    fn throttle_backoff_prefers_headers_and_caps()
    {
        assert_eq!(throttle_backoff_seconds(Some("5"), Some("9"), 0), SAMPLE_RETRY_AFTER_SECS);
        assert_eq!(throttle_backoff_seconds(None, Some("7"), 0), SAMPLE_RESET_ONLY_SECS);
        assert_eq!(throttle_backoff_seconds(None, None, 0), 1);
        assert_eq!(throttle_backoff_seconds(None, None, 1), SAMPLE_BACKOFF_SECS_AT_ONE);
        assert_eq!(throttle_backoff_seconds(None, None, SAMPLE_BACKOFF_ATTEMPT_THREE), SAMPLE_BACKOFF_SECS_AT_THREE);
        assert_eq!(
            throttle_backoff_seconds(Some("3600"), None, 0),
            NEXUS_MAX_BACKOFF_SECS
        );
        assert_eq!(throttle_backoff_seconds(Some("nonsense"), Some("3"), 0), SAMPLE_NONSENSE_RESET_SECS);
    }

    #[test]
    fn parses_nexus_version_and_download_link()
    {
        let (version, name) = parse_nexus_mod(&serde_json::json!({
            "version": "2.1",
            "name": "A Mod"
        }))
        .fixture("mod");
        assert_eq!(version, "2.1"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(name.as_deref(), Some("A Mod"));
        let link = parse_nexus_download_link(&serde_json::json!([
            { "name": "main.zip", "URI": "https://cdn.example/main.zip" }
        ]));
        assert_eq!(link.as_deref(), Some("https://cdn.example/main.zip"));
        assert!(parse_nexus_download_link(&serde_json::json!([
            { "name": "main.zip", "URI": "http://cdn.example/main.zip" }
        ]))
        .is_none());
    }

    #[test]
    fn download_rejects_a_non_https_url()
    {
        let destination = std::env::temp_dir().join("sa-mod-manager-http-reject.zip");
        let error = download_asset(
            "http://example.invalid/update.zip",
            &destination,
            None,
            SAMPLE_CHUNK_BYTES,
        )
        .expect_err("http must be rejected");
        assert!(format!("{error}").contains("HTTPS"));
        assert!(!destination.exists());
    }

    #[test]
    fn a_release_without_a_tag_is_rejected()
    {
        let value = serde_json::json!({ "assets": [] });
        assert!(matches!(
            parse_github_release(&value),
            Err(AppError::Usage(ref message)) if message.contains("tag_name")
        ));
    }

    #[test]
    fn selects_a_release_by_tag_pattern()
    {
        let releases = parse_github_releases(&serde_json::json!([
            { "tag_name": "desktop-v2.0.0", "assets": [] },
            { "tag_name": "android-v1.0.0", "assets": [] },
            { "assets": [] }
        ]));
        assert_eq!(releases.len(), SAMPLE_RELEASE_COUNT);
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            select_github_release(&releases, Some("android"), PrereleaseAllowance::StableOnly)
                .map(|release| release.tag.as_str()),
            Some("android-v1.0.0")
        );
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            select_github_release(&releases, None, PrereleaseAllowance::StableOnly)
                .map(|release| release.tag.as_str()),
            Some("desktop-v2.0.0")
        );
        assert!(select_github_release(&releases, Some("ios"), PrereleaseAllowance::StableOnly).is_none());
        let pre = parse_github_releases(&serde_json::json!([
            { "tag_name": "v2.0.0-rc1", "prerelease": true, "assets": [] },
            { "tag_name": "v1.9.0", "assets": [] }
        ]));
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            select_github_release(&pre, None, PrereleaseAllowance::StableOnly).map(|release| release.tag.as_str()),
            Some("v1.9.0")
        );
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            select_github_release(&pre, None, PrereleaseAllowance::Allow).map(|release| release.tag.as_str()),
            Some("v2.0.0-rc1")
        );
    }

    #[test]
    fn extracts_a_version_after_a_page_marker()
    {
        let html = "<h2>Version: 2.1.4</h2><p>needs GTA 1.0</p>";
        let (version, evidence) =
            extract_page_version(html, Some("Version:")).fixture("version");
        assert_eq!(version, "2.1.4"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(evidence.contains("2.1.4"));
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            extract_page_version(html, None).map(|(version, _)| version),
            Some("2.1.4".to_string())
        );
        assert!(extract_page_version(html, Some("Release:")).is_none());
    }

    #[test]
    fn ignores_svg_version_attributes()
    {
        let html =
            r#"<svg viewBox="0 0 16 16" version="1.1"><path/></svg><p>Version 4.2.0</p>"#;
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            extract_page_version(html, None).map(|(version, _)| version),
            Some("4.2.0".to_string())
        );
    }

    #[test]
    fn reads_a_jsonish_version_without_a_marker()
    {
        let html = r#"<script>{"version":"3.0.1"}</script>"#;
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            extract_page_version(html, None).map(|(version, _)| version),
            Some("3.0.1".to_string())
        );
        assert!(extract_page_version("<p>nothing here</p>", None).is_none());
    }

    #[test]
    fn page_cache_roundtrips()
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-page-cache-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let url = "https://example.invalid/mod";
        let entry = PageVersion {
            version: "1.2.3".to_string(),
            evidence: "Version: 1.2.3".to_string(),
            etag: Some("abc".to_string()),
            last_modified: None,
        };
        write_page_cache(&root, url, Some("Version:"), &entry).fixture("write cache");
        assert!(
            read_page_cache(&root, url, Some("Other:")).is_none(),
            "a different pattern must not reuse the entry"
        );
        let loaded = read_page_cache(&root, url, Some("Version:")).fixture("read cache");
        assert_eq!(loaded.version, "1.2.3"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(loaded.etag.as_deref(), Some("abc"));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
