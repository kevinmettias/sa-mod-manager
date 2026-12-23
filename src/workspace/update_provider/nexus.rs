//! Nexus Mods provider: mod, file and download-link parsing, main-file selection, and the API v1 fetches.

use super::{Serialize, AppError, retry_rate_limited, NEXUS_MAX_BACKOFF_SECS};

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

pub(super) fn string_field(value: &serde_json::Value, key: &str) -> Option<String>
{
    return value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
}

/// Prefer the MAIN-category file, the unique primary one when present, else
/// the newest upload. More than one candidate in the fallback case is an
/// ambiguity error, never a first-file choice.
// multi-match-resolution: nexus main file selection
pub(crate) fn select_nexus_main_file(files: &[NexusFile]) -> Result<Option<&NexusFile>, String>
{
    let mut seen_ids: std::collections::BTreeSet<u64> = std::collections::BTreeSet::new();
    for file in files
    {
        if !seen_ids.insert(file.file_id)
        {
            return Err(format!(
                "release declares file id {} more than once",
                file.file_id
            ));
        }
    }
    let main: Vec<&NexusFile> = files
        .iter()
        .filter(|file| {
            return file.category_id == Some(1)
                || file
                    .category_name
                    .as_deref()
                    .map(|name| return name.eq_ignore_ascii_case("MAIN"))
                    .unwrap_or(false);
        })
        .collect();
    if main.is_empty()
    {
        if files.len() > 1
        {
            let names: Vec<&str> = files.iter().map(|file| return file.name.as_str()).collect();
            return Err(format!(
                "release has more than one file and none is in the MAIN category ({}); use the mod page to choose one",
                names.join(", ")
            ));
        }
        return Ok(files.first());
    }
    let primaries: Vec<&NexusFile> = main.iter().copied().filter(|file| return file.is_primary).collect();
    if primaries.len() > 1
    {
        let names: Vec<&str> = primaries.iter().map(|file| return file.name.as_str()).collect();
        return Err(format!(
            "release has more than one primary MAIN file ({}); use the mod page to choose one",
            names.join(", ")
        ));
    }
    if let Some(primary) = primaries.first()
    {
        return Ok(Some(*primary));
    }
    return Ok(main
        .iter()
        .max_by_key(|file| file.uploaded_time.clone())
        .copied());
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

pub(super) const NEXUS_CONNECT_TIMEOUT_SECS: u64 = 10;

pub(super) const NEXUS_REQUEST_TIMEOUT_SECS: u64 = 20;

pub(super) const NEXUS_METADATA_CONNECT_TIMEOUT_SECS: u64 = 30;

pub(super) const NEXUS_METADATA_TIMEOUT_SECS: u64 = 60;

pub(super) const BYTES_PER_KIB: u64 = 1024;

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
    let file = select_nexus_main_file(&files).map_err(AppError::Usage)?.cloned();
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

pub(super) fn nexus_get_json(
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
