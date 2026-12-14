//! Searching GitHub and Nexus Mods for external package candidates.

use super::{Serialize, Deserialize, AppError};

/// A search asks for at most this many results.
pub(super) const MAX_SEARCH_RESULTS: usize = 50;

pub(super) const SEARCH_TIMEOUT_SECS: u64 = 30;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExternalPackageEntry
{
    pub(crate) provider: String,
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    pub(crate) url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) author: Option<String>,
    pub(crate) stars: u64,
    pub(crate) downloads: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) license: Option<String>,
}

/// Search GitHub repositories as external package candidates. Results are not
/// installable until a release asset is reviewed; the provider label and URL
/// make that distinction explicit. HTTPS only; no personal data is sent.
pub(crate) fn search_github_packages(
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalPackageEntry>, AppError>
{
    let query = query.trim();
    if query.is_empty()
    {
        return Err(AppError::Usage(
            "storefront search needs a non-empty query".to_string(),
        ));
    }
    let limit = limit.clamp(1, MAX_SEARCH_RESULTS);
    let url = format!(
        "https://api.github.com/search/repositories?q={}&per_page={limit}&sort=stars&order=desc",
        percent_encode(query)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, response) =>
            {
                let reset = response
                    .header("X-RateLimit-Remaining")
                    .filter(|remaining| *remaining == "0")
                    .and_then(|_| response.header("X-RateLimit-Reset"))
                    .map(|reset| format!(" (rate limited until unix {reset})"))
                    .unwrap_or_default();
                AppError::Usage(format!("GitHub search returned {code}{reset}"))
            }
            ureq::Error::Transport(transport) =>
            {
                AppError::Tool(format!("GitHub search failed: {transport}"))
            }
        })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "GitHub search redirected away from HTTPS".to_string(),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("GitHub search response unreadable: {err}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("GitHub search response is not JSON: {err}")))?;
    return Ok(parse_github_search(&value, limit));
}

pub(super) fn parse_github_search(
    value: &serde_json::Value,
    limit: usize,
) -> Vec<ExternalPackageEntry>
{
    let Some(items) = value.get("items").and_then(serde_json::Value::as_array)
    else
    {
        return Vec::new();
    };
    return items
        .iter()
        .filter_map(|item| {
            let full_name = item.get("full_name")?.as_str()?.to_string();
            let url = item.get("html_url")?.as_str()?.to_string();
            if !url.starts_with("https://")
            {
                return None;
            }
            Some(ExternalPackageEntry {
                provider: "github".to_string(),
                name: full_name,
                description: item
                    .get("description")
                    .and_then(serde_json::Value::as_str)
                    .filter(|description| !description.trim().is_empty())
                    .map(str::to_string),
                url,
                version: None,
                author: None,
                stars: item
                    .get("stargazers_count")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                downloads: 0,
                updated_at: item
                    .get("updated_at")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
                license: item
                    .get("license")
                    .and_then(|license| license.get("spdx_id"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string),
            })
        })
        .take(limit)
        .collect();
}

pub(super) fn percent_encode(value: &str) -> String
{
    let mut encoded = String::new();
    for byte in value.as_bytes()
    {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~')
        {
            encoded.push(*byte as char);
        }
        else
        {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    return encoded;
}

/// Search Nexus Mods for a game domain. Requires the configured API key; the
/// key is sent only in the `apikey` header and never logged.
pub(crate) fn search_nexus_packages(
    domain: &str,
    query: &str,
    limit: usize,
) -> Result<Vec<ExternalPackageEntry>, AppError>
{
    let domain = domain.trim().to_ascii_lowercase();
    let query = query.trim();
    if domain.is_empty() || query.is_empty()
    {
        return Err(AppError::Usage(
            "Nexus search needs a game domain and a non-empty query".to_string(),
        ));
    }
    let Some(api_key) = super::super::credentials::nexus_api_key().value
    else
    {
        return Err(AppError::Usage(
            "Nexus search needs an API key; store one with `config nexus-key set` or the environment".to_string(),
        ));
    };
    let limit = limit.clamp(1, MAX_SEARCH_RESULTS);
    let url = format!(
        "https://api.nexusmods.com/v1/games/{domain}/mods/search.json?search={}&page=1",
        percent_encode(query)
    );
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .timeout(std::time::Duration::from_secs(SEARCH_TIMEOUT_SECS))
        .user_agent("sa-mod-manager")
        .https_only(true)
        .build();
    let response = agent
        .get(&url)
        .set("apikey", &api_key)
        .set("Accept", "application/json")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, response) =>
            {
                let limit = response
                    .header("X-RL-Remaining")
                    .filter(|remaining| *remaining == "0")
                    .and_then(|_| response.header("X-RL-Reset"))
                    .map(|reset| format!(" (rate limited until unix {reset})"))
                    .unwrap_or_default();
                AppError::Usage(format!("Nexus search returned {code}{limit}"))
            }
            ureq::Error::Transport(transport) =>
            {
                AppError::Tool(format!("Nexus search failed: {transport}"))
            }
        })?;
    if !response.get_url().starts_with("https://")
    {
        return Err(AppError::Usage(
            "Nexus search redirected away from HTTPS".to_string(),
        ));
    }
    let text = response
        .into_string()
        .map_err(|err| AppError::Tool(format!("Nexus response unreadable: {err}")))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|err| AppError::Tool(format!("Nexus response is not JSON: {err}")))?;
    return Ok(parse_nexus_search(&value, &domain, limit));
}

pub(super) fn parse_nexus_search(
    value: &serde_json::Value,
    domain: &str,
    limit: usize,
) -> Vec<ExternalPackageEntry>
{
    let items = value
        .as_array()
        .or_else(|| value.get("mods").and_then(serde_json::Value::as_array));
    let Some(items) = items
    else
    {
        return Vec::new();
    };
    return items
        .iter()
        .filter_map(|item| {
            let mod_id = item.get("mod_id").and_then(serde_json::Value::as_u64)?;
            let name = item.get("name")?.as_str()?.to_string();
            let text = |field: &str| {
                item.get(field)
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
            };
            Some(ExternalPackageEntry {
                provider: "nexus".to_string(),
                name,
                description: text("summary").or_else(|| text("description")),
                url: format!("https://www.nexusmods.com/{domain}/mods/{mod_id}"),
                version: text("version"),
                author: text("author"),
                stars: 0,
                downloads: item
                    .get("downloads")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                updated_at: text("updated_time").or_else(|| text("uploaded_time")),
                license: None,
            })
        })
        .take(limit)
        .collect();
}
