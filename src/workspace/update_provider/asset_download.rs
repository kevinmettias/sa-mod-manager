//! Bounded HTTPS download of an update asset, with SHA-256 verification and byte progress.

use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use super::{Path, AppError, fs, retry_rate_limited, ErrorContext};

pub(super) const DOWNLOAD_CONNECT_TIMEOUT_SECS: u64 = 30;

pub(super) const DOWNLOAD_TIMEOUT_SECS: u64 = 600;

pub(super) const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;

pub(super) const PROGRESS_REPORT_BYTES: u64 = 256 * 1024;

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
        let Some(chunk) = buffer.get(..read) else {
            return Err(AppError::Tool(format!(
                "read {url}: the reader reported more bytes than its buffer holds"
            )));
        };
        // Saturating: an overflowing total cannot wrap back under the limit.
        total = total.saturating_add(read as u64);
        if total > max_bytes
        {
            let _ = fs::remove_file(&partial);
            return Err(AppError::Usage(format!(
                "update download exceeded the {max_bytes}-byte limit"
            )));
        }
        hasher.update(chunk);
        file.write_all(chunk)
            .with_context(|| format!("write {}", partial.display()))?;
        if total.saturating_sub(last_reported) >= PROGRESS_REPORT_BYTES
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
