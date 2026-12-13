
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
