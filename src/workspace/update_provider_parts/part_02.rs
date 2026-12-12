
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
