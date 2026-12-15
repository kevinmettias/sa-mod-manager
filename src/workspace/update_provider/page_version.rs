//! Mod-page provider: the scanned `PageVersion` and its conditional HTTPS fetch.

use std::io::Read;
use super::{Serialize, Deserialize, AppError, NEXUS_METADATA_CONNECT_TIMEOUT_SECS, NEXUS_METADATA_TIMEOUT_SECS, retry_rate_limited, extract_page_version};

pub(super) const HTTP_NOT_MODIFIED: u16 = 304;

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

pub(super) const MAX_PAGE_BYTES: usize = 4 * 1024 * 1024;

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
    // One byte past the limit is enough to tell an oversized page.
    let mut reader = response.into_reader().take((MAX_PAGE_BYTES as u64).saturating_add(1));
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
